package org.plentysoftware.shell;

import android.content.Context;
import android.database.Cursor;
import android.provider.ContactsContract;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Contacts' birthdays and anniversaries, read only (docs/SHELL.md "Contacts"; Plenty Calendar's Add contact birthdays,
 * branch calendar-core): each person's name, the date as the contact has it, the kind, and the contact's lookup key.
 * Only with READ_CONTACTS, which the app asks for first. Nothing is kept here or logged.
 */
public final class PlentyContacts {
    private PlentyContacts() {}

    public static String dates(Context c) {
        JSONArray out = new JSONArray();
        String[] cols = {
            ContactsContract.Contacts.DISPLAY_NAME, ContactsContract.CommonDataKinds.Event.START_DATE,
            ContactsContract.CommonDataKinds.Event.TYPE, ContactsContract.Contacts.LOOKUP_KEY,
        };
        String where = ContactsContract.Data.MIMETYPE + " = ?";
        String[] args = {ContactsContract.CommonDataKinds.Event.CONTENT_ITEM_TYPE};
        try (Cursor cur = c.getContentResolver().query(ContactsContract.Data.CONTENT_URI, cols, where, args, null)) {
            while (cur != null && cur.moveToNext() && out.length() < 20000) {
                int type = cur.getInt(2);
                String kind = type == ContactsContract.CommonDataKinds.Event.TYPE_BIRTHDAY ? "birthday"
                    : type == ContactsContract.CommonDataKinds.Event.TYPE_ANNIVERSARY ? "anniversary" : "";
                if (kind.isEmpty()) continue;
                out.put(new JSONObject()
                    .put("name", cur.getString(0) == null ? "" : cur.getString(0))
                    .put("date", cur.getString(1) == null ? "" : cur.getString(1))
                    .put("kind", kind)
                    .put("contact", cur.getString(3) == null ? "" : cur.getString(3)));
            }
        } catch (Exception e) {
            Log.w("PlentyContacts", "the contacts couldn't be read: " + e.getClass().getSimpleName());
        }
        return out.toString();
    }

    /**
     * Where a new contact goes (Plenty Core 0.34.6): the phone's default account for new contacts as {name, type},
     * or "" for the phone itself (no account). Android 14 and later have one the person chooses in Contacts'
     * settings; a contact put in with no account where that default is a Google account may be refused or hidden on
     * Android 16, so an app puts it in this account. Read by its name, so it builds against any Android.
     */
    public static String defaultAccount(Context c) {
        if (android.os.Build.VERSION.SDK_INT < 34) return "";
        try {
            java.lang.reflect.Method m = ContactsContract.Settings.class.getMethod("getDefaultAccount",
                    android.content.ContentResolver.class);
            Object a = m.invoke(null, c.getContentResolver());
            if (!(a instanceof android.accounts.Account)) return "";
            android.accounts.Account account = (android.accounts.Account) a;
            JSONObject o = new JSONObject();
            o.put("name", account.name);
            o.put("type", account.type);
            return o.toString();
        } catch (Exception e) {
            Log.w("PlentyContacts", "the default account couldn't be read: " + e.getClass().getSimpleName());
            return "";
        }
    }
}
