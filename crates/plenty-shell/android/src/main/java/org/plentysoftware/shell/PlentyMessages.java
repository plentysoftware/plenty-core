package org.plentysoftware.shell;

import android.app.Notification;
import android.app.NotificationManager;
import android.app.Person;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Parcelable;
import android.service.notification.StatusBarNotification;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/**
 * Message notices (Plenty Core 0.34.5; docs/SHELL.md "Notify"): a text's notification as Android's MessagingStyle,
 * CATEGORY_MESSAGE, the sender as a Person with the contact's lookup address (or tel: and the number) and whether
 * they're starred, everyone in it added to the notice, and a long-lived conversation shortcut, so Do Not Disturb's
 * "messages from contacts / starred contacts" match the sender and Android lists it with the conversations. The
 * lines, the people and their addresses are worked out in Rust (plenty_shell::conversation); this only hands them to
 * Android. A notice already showing keeps its earlier lines, so a second text adds to it. Numbers and words are never
 * logged.
 */
public final class PlentyMessages {
    static final String TAG = "PlentyMessages";
    /** Android's MessagingStyle.MAXIMUM_RETAINED_MESSAGES. */
    static final int MOST = 25;
    /** ShortcutInfo.SHORTCUT_CATEGORY_CONVERSATION. */
    static final String CONVERSATION = "android.shortcut.conversation";

    private PlentyMessages() {}

    /** A Person from Rust's {"name", "uri", "key", "starred"} (Android 9 and later). */
    static Person person(JSONObject p) {
        if (Build.VERSION.SDK_INT < 28) return null;
        Person.Builder b = new Person.Builder().setName(p.optString("name"));
        String uri = p.optString("uri");
        if (!uri.isEmpty()) b.setUri(uri);
        String key = p.optString("key");
        if (!key.isEmpty()) b.setKey(key);
        return b.setImportant(p.optBoolean("starred")).build();
    }

    /** One line kept from the notice already showing. */
    private static final class Kept {
        final CharSequence text;
        final long at;
        final Person from;
        final CharSequence fromName;

        Kept(CharSequence text, long at, Person from, CharSequence fromName) {
            this.text = text;
            this.at = at;
            this.from = from;
            this.fromName = fromName;
        }
    }

    /** The lines of notice `id` already showing (its MessagingStyle's), oldest first; none when it isn't showing. */
    @SuppressWarnings("deprecation")
    private static List<Kept> earlier(Context c, int id) {
        List<Kept> out = new ArrayList<>();
        try {
            NotificationManager nm = c.getSystemService(NotificationManager.class);
            if (nm == null) return out;
            for (StatusBarNotification s : nm.getActiveNotifications()) {
                if (s.getId() != id || s.getTag() != null) continue;
                Bundle extras = s.getNotification().extras;
                Parcelable[] lines = extras == null ? null : extras.getParcelableArray(Notification.EXTRA_MESSAGES);
                if (lines == null) return out;
                for (Parcelable x : lines) {
                    if (!(x instanceof Bundle)) continue;
                    Bundle m = (Bundle) x;
                    CharSequence text = m.getCharSequence("text");
                    if (text == null) continue;
                    Person from = null;
                    if (Build.VERSION.SDK_INT >= 28) {
                        Parcelable p = m.getParcelable("sender_person");
                        if (p instanceof Person) from = (Person) p;
                    }
                    out.add(new Kept(text, m.getLong("time"), from, m.getCharSequence("sender")));
                }
                return out;
            }
        } catch (Exception e) {
            Log.w(TAG, "the notice's earlier lines couldn't be read: " + e.getClass().getSimpleName());
        }
        return out;
    }

    /**
     * Puts the message style on `b` for notice `id`: {"me", "group", "lines": [{"text", "at", "from": a person or
     * null for this phone's own}], "people": [person], "earlier": keep the lines already showing, "shortcut": {"id",
     * "label", "open"} or null}. Throws when Android refuses it (Rust then shows the notice the usual way).
     */
    @SuppressWarnings("deprecation")
    public static void style(Context c, Notification.Builder b, int id, String json) throws Exception {
        JSONObject o = new JSONObject(json);
        boolean persons = Build.VERSION.SDK_INT >= 28;
        String meName = o.optString("me", "You");
        Notification.MessagingStyle style = persons
            ? new Notification.MessagingStyle(new Person.Builder().setName(meName).build())
            : new Notification.MessagingStyle(meName);
        JSONArray lines = o.optJSONArray("lines");
        int count = lines == null ? 0 : lines.length();
        // the lines already showing first (a second text adds to the notice), each once, the newest MOST in all
        List<Kept> keep = new ArrayList<>();
        if (o.optBoolean("earlier")) {
            Set<String> fresh = new HashSet<>();
            for (int i = 0; i < count; i++) {
                JSONObject l = lines.optJSONObject(i);
                if (l != null) fresh.add(l.optLong("at") + "\n" + l.optString("text"));
            }
            for (Kept k : earlier(c, id)) if (!fresh.contains(k.at + "\n" + k.text)) keep.add(k);
            int room = Math.max(0, MOST - count);
            if (keep.size() > room) keep = new ArrayList<>(keep.subList(keep.size() - room, keep.size()));
        }
        for (Kept k : keep) {
            if (persons) style.addMessage(k.text, k.at, k.from);
            else style.addMessage(k.text, k.at, k.fromName);
        }
        for (int i = 0; i < count; i++) {
            JSONObject l = lines.optJSONObject(i);
            if (l == null) continue;
            JSONObject from = l.optJSONObject("from");
            if (persons) style.addMessage(l.optString("text"), l.optLong("at"), from == null ? null : person(from));
            else style.addMessage(l.optString("text"), l.optLong("at"), from == null ? null : from.optString("name"));
        }
        String group = o.optString("group");
        if (!group.isEmpty()) {
            style.setConversationTitle(group);
            if (persons) style.setGroupConversation(true);
        }
        b.setStyle(style);
        b.setCategory(Notification.CATEGORY_MESSAGE);
        // high priority for a heads-up where the channel doesn't decide it
        b.setPriority(Notification.PRIORITY_HIGH);
        JSONArray people = o.optJSONArray("people");
        List<Person> all = new ArrayList<>();
        for (int i = 0; people != null && i < people.length(); i++) {
            JSONObject p = people.optJSONObject(i);
            if (p == null) continue;
            if (persons) {
                Person who = person(p);
                all.add(who);
                b.addPerson(who);
            } else if (!p.optString("uri").isEmpty()) {
                b.addPerson(p.optString("uri"));
            }
        }
        JSONObject sc = o.optJSONObject("shortcut");
        if (sc != null && !sc.optString("id").isEmpty()) {
            String sid = sc.optString("id");
            conversation(c, sid, sc.optString("label"), sc.optString("open"), all);
            b.setShortcutId(sid);
            // a chat bubble (Plenty Core 0.35.1, C-T3), only when the app asks: the conversation's shortcut opens in it
            if (o.optBoolean("bubble", false) && Build.VERSION.SDK_INT >= 30) {
                try {
                    b.setBubbleMetadata(new Notification.BubbleMetadata.Builder(sid).setDesiredHeight(600).build());
                } catch (Exception e) {
                    Log.w(TAG, "the bubble couldn't be offered: " + e.getClass().getSimpleName());
                }
            }
        }
    }

    /**
     * The conversation's long-lived sharing shortcut (Android 11 and later make a notice a conversation only with
     * one): its id, its words, the people in it, and the app opened at `open` (plenty_open). Pushed and reported as
     * used; a failure only leaves the notice without it.
     */
    private static void conversation(Context c, String id, String label, String open, List<Person> people) {
        if (Build.VERSION.SDK_INT < 30) return;
        try {
            ShortcutManager sm = c.getSystemService(ShortcutManager.class);
            if (sm == null) return;
            Intent launch = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
            if (launch == null) return;
            launch.setAction(Intent.ACTION_VIEW);
            if (!open.isEmpty()) launch.putExtra("plenty_open", open);
            Set<String> cats = new HashSet<>();
            cats.add(CONVERSATION);
            ShortcutInfo.Builder sb = new ShortcutInfo.Builder(c, id)
                .setShortLabel(label.isEmpty() ? id : label)
                .setLongLived(true)
                .setCategories(cats)
                .setIntent(launch);
            if (!people.isEmpty()) sb.setPersons(people.toArray(new Person[0]));
            sm.pushDynamicShortcut(sb.build());
            sm.reportShortcutUsed(id);
        } catch (Exception e) {
            Log.w(TAG, "the conversation's shortcut couldn't be made: " + e.getClass().getSimpleName());
        }
    }
}
