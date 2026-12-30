package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.graphics.drawable.Icon;
import android.net.Uri;
import android.os.Build;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * Reminders (docs/SHELL.md "Reminders"): a notification at a time, with buttons. The app's Rust plans them
 * (plenty_shell::remind); this keeps the plan in the app's own files, sets each with Android's exact alarms (as close
 * as Android allows when exact alarms aren't allowed), and when one comes due posts its notification straight from
 * the plan (words, channel, buttons), takes it out of the plan, then tells Rust. After a restart, a clock or time-zone
 * change, an update and a change to exact alarms it sets them all again from the file alone; one that came due while
 * the phone was off is shown late (up to LATE), older ones are handed to Rust as missed. A button goes through
 * PlentyNotice to the app's notification hook, as every notification button does. Not final: an app that must keep an
 * older receiver name (To Do's TodoReminderReceiver, which alarms the Kotlin app set point at) declares a one-line
 * subclass.
 */
public class PlentyReminder extends BroadcastReceiver {
    static final String TAG = "PlentyReminder";
    static final String REMIND = "org.plentysoftware.shell.REMIND";
    static final String FILE = "plenty_reminders.json";
    /** The reminders shown, by id and due time (PlentyOnce), so none is delivered twice for one time. */
    static final String SHOWN = "plenty_reminders_shown.txt";
    /** A reminder that came due while the phone was off is still shown if it's no later than this. */
    static final long LATE = 12 * 60 * 60_000L;
    private static final Object LOCK = new Object();

    private static native void event(Context context, String kind, String id, long n);

    /** Hands an event to the app's Rust; never throws (the notification is already up). */
    static void tell(Context c, String kind, String id, long n) {
        try {
            PlentyRust.load(c);
            event(c, kind, id == null ? "" : id, n);
        } catch (Throwable t) {
            Log.w(TAG, "an event couldn't reach Rust: " + kind, t);
        }
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        Context c = context.getApplicationContext() != null ? context.getApplicationContext() : context;
        String action = intent.getAction();
        if (action == null) action = REMIND;
        switch (action) {
            case Intent.ACTION_BOOT_COMPLETED: reset(c, "boot"); break;
            case Intent.ACTION_TIME_CHANGED: reset(c, "time"); break;
            case Intent.ACTION_TIMEZONE_CHANGED: reset(c, "zone"); break;
            case Intent.ACTION_MY_PACKAGE_REPLACED: reset(c, "update"); break;
            case "android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED": reset(c, "exact"); break;
            default: {
                String id = intent.getStringExtra("id");
                if (id == null && intent.getData() != null) id = intent.getData().getSchemeSpecificPart();
                if (id == null || id.isEmpty()) {
                    // an alarm the older app set with nothing in it (Wallet 0.20.4's PassAlarmReceiver): set the
                    // plan again, and Rust plans the next one
                    reset(c, "older");
                    return;
                }
                String word = action.substring(action.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
                if (REMIND.equals(action) || "due".equals(word)) {
                    if (!due(c, id)) tell(c, "older", id + "\u001f" + word, 0);
                } else {
                    // a button on a notification the older app posted (To Do 0.20.4's Done): Rust decides
                    tell(c, "older", id + "\u001f" + word, 0);
                }
            }
        }
    }

    /**
     * A planned reminder came due: shows it, takes it out of the plan, tells Rust, once for its due time (Plenty Core
     * 0.34.7: an alarm going off again for one already shown, as after a clock change, is dropped). False if it was
     * never planned or shown here (an older app's alarm).
     */
    private static boolean due(Context c, String id) {
        JSONObject r = null;
        synchronized (LOCK) {
            JSONArray all = read(c);
            JSONArray keep = new JSONArray();
            for (int i = 0; i < all.length(); i++) {
                JSONObject o = all.optJSONObject(i);
                if (o == null) continue;
                if (id.equals(o.optString("id"))) r = o;
                else keep.put(o);
            }
            PlentyOnce once = shown(c);
            if (r == null) {
                if (!once.delivered(id)) return false;
                Log.i(TAG, "a reminder's alarm went off again after it was shown: not delivered twice");
                return true;
            }
            write(c, keep);
            if (!once.first(id, r.optLong("at"))) {
                Log.i(TAG, "a reminder came again for the same time: not delivered twice");
                return true;
            }
            keepShown(c, once);
            show(c, r);
        }
        tell(c, "shown", id, 0);
        return true;
    }

    /** Sets every reminder again; shows the ones that came due while the phone was off. */
    private static void reset(Context c, String why) {
        List<JSONObject> late = new ArrayList<>();
        List<JSONObject> missed = new ArrayList<>();
        synchronized (LOCK) {
            long now = System.currentTimeMillis();
            JSONArray all = read(c);
            JSONArray keep = new JSONArray();
            for (int i = 0; i < all.length(); i++) {
                JSONObject r = all.optJSONObject(i);
                if (r == null || r.optString("id").isEmpty()) continue;
                long at = r.optLong("at");
                if (at > now) keep.put(r);
                else if (at > now - LATE) late.add(r);
                else missed.add(r);
            }
            if (!late.isEmpty() || !missed.isEmpty()) write(c, keep);
            // their alarms are in the past now: taken away, or they'd go off at once and come a second time
            for (JSONObject r : late) cancelOne(c, r.optString("id"));
            for (JSONObject r : missed) cancelOne(c, r.optString("id"));
            PlentyOnce once = shown(c);
            List<JSONObject> again = new ArrayList<>();
            for (JSONObject r : late) if (!once.first(r.optString("id"), r.optLong("at"))) again.add(r);
            late.removeAll(again);
            if (!late.isEmpty()) keepShown(c, once);
            for (JSONObject r : late) show(c, r);
            for (int i = 0; i < keep.length(); i++) setOne(c, keep.optJSONObject(i));
            Log.i(TAG, "reminders set again (" + why + "): " + keep.length() + ", late " + late.size() + ", missed " + missed.size());
        }
        for (JSONObject r : late) tell(c, "late", r.optString("id"), r.optLong("at"));
        for (JSONObject r : missed) tell(c, "missed", r.optString("id"), r.optLong("at"));
        tell(c, "reset", why, 0);
    }

    // ---------------------------------------------------------------- from Rust

    /** The whole plan: sets each reminder, takes away the ones no longer in it. */
    public static void replace(Context c, String json) {
        synchronized (LOCK) {
            Set<String> before = ids(read(c));
            JSONArray all;
            try {
                all = new JSONObject(json).optJSONArray("reminders");
            } catch (Exception e) {
                all = null;
            }
            if (all == null) all = new JSONArray();
            JSONArray keep = new JSONArray();
            for (int i = 0; i < all.length(); i++) {
                JSONObject r = all.optJSONObject(i);
                if (r != null && !r.optString("id").isEmpty() && r.optLong("at") > 0) keep.put(r);
            }
            write(c, keep);
            Set<String> after = ids(keep);
            for (String id : before) if (!after.contains(id)) cancelOne(c, id);
            for (int i = 0; i < keep.length(); i++) setOne(c, keep.optJSONObject(i));
        }
    }

    /** One reminder, replacing any with its id. */
    public static void set(Context c, String json) {
        synchronized (LOCK) {
            JSONObject r;
            try {
                r = new JSONObject(json);
            } catch (Exception e) {
                return;
            }
            String id = r.optString("id");
            if (id.isEmpty()) return;
            JSONArray all = read(c);
            JSONArray keep = new JSONArray();
            for (int i = 0; i < all.length(); i++) {
                JSONObject o = all.optJSONObject(i);
                if (o != null && !id.equals(o.optString("id"))) keep.put(o);
            }
            keep.put(r);
            write(c, keep);
            setOne(c, r);
        }
    }

    /** Takes a reminder away (its notification, if showing, stays: the app takes that away by its number). */
    public static void cancel(Context c, String id) {
        synchronized (LOCK) {
            JSONArray all = read(c);
            JSONArray keep = new JSONArray();
            for (int i = 0; i < all.length(); i++) {
                JSONObject o = all.optJSONObject(i);
                if (o != null && !id.equals(o.optString("id"))) keep.put(o);
            }
            write(c, keep);
            cancelOne(c, id);
        }
    }

    /** The plan as the file holds it, for Rust. */
    public static String planned(Context c) {
        synchronized (LOCK) {
            try {
                return new JSONObject().put("reminders", read(c)).toString();
            } catch (Exception e) {
                return "{\"reminders\":[]}";
            }
        }
    }

    /** Whether Android lets the app remind on the minute ("Alarms and reminders"; always before Android 12). */
    public static boolean canExact(Context c) {
        if (Build.VERSION.SDK_INT < 31) return true;
        AlarmManager am = c.getSystemService(AlarmManager.class);
        return am != null && am.canScheduleExactAlarms();
    }

    // ---------------------------------------------------------------- Android's alarms

    // canScheduleExactAlarms() is tested just before (with a fallback to an inexact alarm); kept in case Lint reads only the manifest
    @SuppressLint("MissingPermission")
    private static void setOne(Context c, JSONObject r) {
        if (r == null) return;
        String id = r.optString("id");
        long at = r.optLong("at");
        if (id.isEmpty() || at <= 0) return;
        AlarmManager am = c.getSystemService(AlarmManager.class);
        if (am == null) return;
        PendingIntent fire = fire(c, id);
        try {
            if (Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, fire);
            else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, fire);
        } catch (SecurityException e) {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, fire);
        }
    }

    private static void cancelOne(Context c, String id) {
        AlarmManager am = c.getSystemService(AlarmManager.class);
        PendingIntent fire = fire(c, id);
        if (am != null) am.cancel(fire);
        fire.cancel();
    }

    private static PendingIntent fire(Context c, String id) {
        Intent i = new Intent(REMIND).setComponent(PlentyParts.find(c, PlentyReminder.class, PlentyParts.RECEIVER))
            .setData(Uri.fromParts("plentyremind", id, null)).putExtra("id", id);
        return PendingIntent.getBroadcast(c, 0, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    // ---------------------------------------------------------------- the notification

    // the name is one of the app's own resources, looked up at run time: the shell is a library and can't see the app's R
    @SuppressLint("DiscouragedApi")
    private static int smallIcon(Context c) {
        int own = c.getResources().getIdentifier("plenty_notification", "drawable", c.getPackageName());
        if (own != 0) return own;
        int app = c.getApplicationInfo().icon;
        return app != 0 ? app : android.R.drawable.ic_dialog_info;
    }

    /** Posts a reminder's notification from its plan entry: a tap opens the app at its place; its buttons go to Rust. */
    static void show(Context c, JSONObject r) {
        try {
            // a quiet reminder (plenty_shell::remind::QUIET) shows nothing: the app does the work when it hears of it
            if ("plenty-quiet".equals(r.optString("channel"))) return;
            NotificationManager nm = c.getSystemService(NotificationManager.class);
            if (nm == null) return;
            int note = r.optInt("note");
            int icon = smallIcon(c);
            String text = r.optString("text");
            Notification.Builder b = new Notification.Builder(c, r.optString("channel", "reminders"))
                .setSmallIcon(icon)
                .setContentTitle(r.optString("title"))
                .setContentText(text)
                .setStyle(new Notification.BigTextStyle().bigText(text))
                .setAutoCancel(true)
                .setCategory(Notification.CATEGORY_REMINDER)
                .setShowWhen(true)
                .setWhen(r.optLong("at"));
            Intent open = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
            if (open != null) {
                String place = r.optString("open");
                if (!place.isEmpty()) open.putExtra("plenty_open", place);
                open.setData(Uri.fromParts("plentyremind", r.optString("id"), null));
                b.setContentIntent(PendingIntent.getActivity(c, note, open,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
            }
            JSONArray buttons = r.optJSONArray("buttons");
            for (int i = 0; buttons != null && i < buttons.length() && i < 3; i++) {
                JSONObject btn = buttons.optJSONObject(i);
                if (btn == null) continue;
                String id = btn.optString("id");
                String place = btn.optString("open");
                if (!place.isEmpty()) {
                    // a button that opens the app at a place (Wallet's Show pass)
                    Intent o = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
                    if (o == null) continue;
                    o.putExtra("plenty_open", place).setData(Uri.fromParts("plentyremind", r.optString("id") + "/" + i, null));
                    PendingIntent po = PendingIntent.getActivity(c, note * 8 + i, o,
                        PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
                    b.addAction(new Notification.Action.Builder(Icon.createWithResource(c, icon), btn.optString("label"), po).build());
                    continue;
                }
                Intent t = new Intent(c, PlentyNotice.class).setAction("org.plentysoftware.shell.NOTICE." + note + "." + id)
                    .putExtra("action", id).putExtra("note", note);
                PendingIntent pi = PendingIntent.getBroadcast(c, note * 8 + i, t,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
                b.addAction(new Notification.Action.Builder(Icon.createWithResource(c, icon), btn.optString("label"), pi).build());
            }
            nm.notify(note, b.build());
        } catch (SecurityException e) {
            Log.i(TAG, "notifications aren't allowed: a reminder wasn't shown");
        } catch (Exception e) {
            Log.w(TAG, "a reminder couldn't be shown", e);
        }
    }

    // ---------------------------------------------------------------- the plan file (the app's own files)

    private static File file(Context c) {
        Context app = c.getApplicationContext() != null ? c.getApplicationContext() : c;
        return new File(app.getFilesDir(), FILE);
    }

    static JSONArray read(Context c) {
        try {
            File f = file(c);
            if (!f.exists()) return new JSONArray();
            String text = new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8);
            JSONArray a = new JSONObject(text).optJSONArray("reminders");
            return a != null ? a : new JSONArray();
        } catch (Exception e) {
            Log.w(TAG, "the plan couldn't be read", e);
            return new JSONArray();
        }
    }

    private static void write(Context c, JSONArray all) {
        try {
            File f = file(c);
            File dir = f.getParentFile();
            if (dir != null && !dir.exists()) dir.mkdirs();
            File tmp = new File(dir, FILE + ".plenty-new");
            try (FileOutputStream out = new FileOutputStream(tmp)) {
                out.write(new JSONObject().put("reminders", all).toString().getBytes(StandardCharsets.UTF_8));
                out.getFD().sync();
            }
            if (!tmp.renameTo(f)) Log.w(TAG, "the plan couldn't be put in place");
        } catch (Exception e) {
            Log.w(TAG, "the plan couldn't be written", e);
        }
    }

    private static PlentyOnce shown(Context c) {
        try {
            File f = new File(file(c).getParentFile(), SHOWN);
            if (!f.exists()) return new PlentyOnce(null);
            return new PlentyOnce(new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8));
        } catch (Exception e) {
            Log.w(TAG, "the reminders shown couldn't be read", e);
            return new PlentyOnce(null);
        }
    }

    private static void keepShown(Context c, PlentyOnce once) {
        try {
            File dir = file(c).getParentFile();
            if (dir != null && !dir.exists()) dir.mkdirs();
            File tmp = new File(dir, SHOWN + ".plenty-new");
            try (FileOutputStream out = new FileOutputStream(tmp)) {
                out.write(once.text().getBytes(StandardCharsets.UTF_8));
                out.getFD().sync();
            }
            if (!tmp.renameTo(new File(dir, SHOWN))) Log.w(TAG, "the reminders shown couldn't be put in place");
        } catch (Exception e) {
            Log.w(TAG, "the reminders shown couldn't be written", e);
        }
    }

    private static Set<String> ids(JSONArray all) {
        Set<String> out = new HashSet<>();
        for (int i = 0; i < all.length(); i++) {
            JSONObject r = all.optJSONObject(i);
            if (r != null) out.add(r.optString("id"));
        }
        return out;
    }
}
