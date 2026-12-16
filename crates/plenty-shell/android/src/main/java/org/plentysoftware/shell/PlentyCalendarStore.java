package org.plentysoftware.shell;

import android.content.ContentProviderOperation;
import android.content.ContentProviderResult;
import android.content.ContentResolver;
import android.content.ContentUris;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.provider.CalendarContract;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Iterator;

/**
 * Android's calendar store, both ways (docs/SHELL.md "Calendar store"; Plenty Calendar's phone accounts and its own
 * read-only account for Show in other apps, branch calendar-core): the calendars with what Rust needs to tell them
 * apart, one calendar's events (the stored rows, not the times they happen) with their reminders and people, a list
 * of changes applied in one batch, and asking the accounts to sync. No logic here: Rust says what to write. Nothing
 * read goes to the log.
 */
public final class PlentyCalendarStore {
    private PlentyCalendarStore() {}

    private static final int MAX = 20000;

    public static String calendars(Context c) {
        JSONArray out = new JSONArray();
        String[] cols = {
            CalendarContract.Calendars._ID, CalendarContract.Calendars.NAME,
            CalendarContract.Calendars.CALENDAR_DISPLAY_NAME, CalendarContract.Calendars.ACCOUNT_NAME,
            CalendarContract.Calendars.ACCOUNT_TYPE, CalendarContract.Calendars.CALENDAR_COLOR,
            CalendarContract.Calendars.VISIBLE, CalendarContract.Calendars.CALENDAR_ACCESS_LEVEL,
            CalendarContract.Calendars.OWNER_ACCOUNT, CalendarContract.Calendars.SYNC_EVENTS,
        };
        try (Cursor cur = c.getContentResolver().query(CalendarContract.Calendars.CONTENT_URI, cols, null, null, null)) {
            while (cur != null && cur.moveToNext() && out.length() < MAX) {
                out.put(new JSONObject()
                    .put("id", cur.getLong(0))
                    .put("key", text(cur.getString(1)))
                    .put("name", text(cur.getString(2)))
                    .put("account", text(cur.getString(3)))
                    .put("account_type", text(cur.getString(4)))
                    .put("colour", cur.getInt(5))
                    .put("visible", cur.getInt(6) == 1)
                    .put("access", cur.getInt(7))
                    .put("owner", text(cur.getString(8)))
                    .put("sync", cur.getInt(9) == 1));
            }
        } catch (Exception e) {
            Log.w("PlentyCalendarStore", "the calendars couldn't be read: " + e.getClass().getSimpleName());
        }
        return out.toString();
    }

    public static String events(Context c, long calendar) {
        JSONArray out = new JSONArray();
        String[] cols = {
            CalendarContract.Events._ID, CalendarContract.Events.TITLE, CalendarContract.Events.DESCRIPTION,
            CalendarContract.Events.EVENT_LOCATION, CalendarContract.Events.DTSTART, CalendarContract.Events.DTEND,
            CalendarContract.Events.DURATION, CalendarContract.Events.ALL_DAY, CalendarContract.Events.EVENT_TIMEZONE,
            CalendarContract.Events.RRULE, CalendarContract.Events.EXDATE, CalendarContract.Events.STATUS,
            CalendarContract.Events.AVAILABILITY, CalendarContract.Events.ACCESS_LEVEL,
            CalendarContract.Events.EVENT_COLOR, CalendarContract.Events.SYNC_DATA1, CalendarContract.Events.SYNC_DATA2,
            CalendarContract.Events.ORGANIZER, CalendarContract.Events.ORIGINAL_ID,
            CalendarContract.Events.ORIGINAL_INSTANCE_TIME,
        };
        try (Cursor cur = c.getContentResolver().query(CalendarContract.Events.CONTENT_URI, cols,
            CalendarContract.Events.CALENDAR_ID + " = ? AND " + CalendarContract.Events.DELETED + " = 0",
            new String[] {Long.toString(calendar)}, null)) {
            while (cur != null && cur.moveToNext() && out.length() < MAX) {
                long id = cur.getLong(0);
                out.put(new JSONObject()
                    .put("id", id)
                    .put("title", text(cur.getString(1)))
                    .put("description", text(cur.getString(2)))
                    .put("location", text(cur.getString(3)))
                    .put("dtstart", cur.getLong(4))
                    .put("dtend", cur.isNull(5) ? 0 : cur.getLong(5))
                    .put("duration", text(cur.getString(6)))
                    .put("all_day", cur.getInt(7) == 1)
                    .put("tz", text(cur.getString(8)))
                    .put("rrule", text(cur.getString(9)))
                    .put("exdate", text(cur.getString(10)))
                    .put("status", cur.isNull(11) ? 1 : cur.getInt(11))
                    .put("availability", cur.getInt(12))
                    .put("access", cur.getInt(13))
                    .put("colour", cur.isNull(14) ? 0 : cur.getInt(14))
                    .put("sync1", text(cur.getString(15)))
                    .put("sync2", text(cur.getString(16)))
                    .put("organizer", text(cur.getString(17)))
                    .put("original_id", cur.isNull(18) ? 0 : cur.getLong(18))
                    .put("original_time", cur.isNull(19) ? 0 : cur.getLong(19))
                    .put("reminders", reminders(c, id))
                    .put("attendees", attendees(c, id)));
            }
        } catch (Exception e) {
            Log.w("PlentyCalendarStore", "the events couldn't be read: " + e.getClass().getSimpleName());
        }
        return out.toString();
    }

    private static JSONArray reminders(Context c, long event) throws Exception {
        JSONArray out = new JSONArray();
        String[] cols = {CalendarContract.Reminders.MINUTES, CalendarContract.Reminders.METHOD};
        try (Cursor cur = c.getContentResolver().query(CalendarContract.Reminders.CONTENT_URI, cols,
            CalendarContract.Reminders.EVENT_ID + " = ?", new String[] {Long.toString(event)}, null)) {
            while (cur != null && cur.moveToNext()) {
                out.put(new JSONObject().put("minutes", cur.getInt(0)).put("method", cur.getInt(1)));
            }
        }
        return out;
    }

    private static JSONArray attendees(Context c, long event) throws Exception {
        JSONArray out = new JSONArray();
        String[] cols = {
            CalendarContract.Attendees.ATTENDEE_NAME, CalendarContract.Attendees.ATTENDEE_EMAIL,
            CalendarContract.Attendees.ATTENDEE_STATUS, CalendarContract.Attendees.ATTENDEE_RELATIONSHIP,
        };
        try (Cursor cur = c.getContentResolver().query(CalendarContract.Attendees.CONTENT_URI, cols,
            CalendarContract.Attendees.EVENT_ID + " = ?", new String[] {Long.toString(event)}, null)) {
            while (cur != null && cur.moveToNext()) {
                out.put(new JSONObject()
                    .put("name", text(cur.getString(0)))
                    .put("email", text(cur.getString(1)))
                    .put("status", cur.getInt(2))
                    .put("relationship", cur.getInt(3)));
            }
        }
        return out;
    }

    private static Uri table(String name) {
        switch (name) {
            case "calendars": return CalendarContract.Calendars.CONTENT_URI;
            case "reminders": return CalendarContract.Reminders.CONTENT_URI;
            case "attendees": return CalendarContract.Attendees.CONTENT_URI;
            default: return CalendarContract.Events.CONTENT_URI;
        }
    }

    private static Uri asAccount(Uri uri, String account) {
        if (account == null || account.isEmpty()) return uri;
        return uri.buildUpon()
            .appendQueryParameter(CalendarContract.CALLER_IS_SYNCADAPTER, "true")
            .appendQueryParameter(CalendarContract.Calendars.ACCOUNT_NAME, account)
            .appendQueryParameter(CalendarContract.Calendars.ACCOUNT_TYPE, CalendarContract.ACCOUNT_TYPE_LOCAL)
            .build();
    }

    private static ContentValues values(JSONObject v) throws Exception {
        ContentValues out = new ContentValues();
        if (v == null) return out;
        Iterator<String> keys = v.keys();
        while (keys.hasNext()) {
            String k = keys.next();
            Object x = v.get(k);
            if (x == JSONObject.NULL) out.putNull(k);
            else if (x instanceof Boolean) out.put(k, ((Boolean) x) ? 1 : 0);
            else if (x instanceof Integer) out.put(k, (Integer) x);
            else if (x instanceof Long) out.put(k, (Long) x);
            else if (x instanceof Number) out.put(k, ((Number) x).longValue());
            else out.put(k, x.toString());
        }
        return out;
    }

    /**
     * Applies changes in one batch: each {op: insert|update|delete, table, id, values, event_ref, event_id}. As
     * `account` (Calendar's own local account) when it isn't empty. `event_ref` names an earlier insert whose new id
     * fills `event_id` (a new event's reminders). Answers the new ids (or rows changed) in order, or {"error": …}.
     */
    public static String apply(Context c, String ops, String account) {
        try {
            JSONArray list = new JSONArray(ops);
            ArrayList<ContentProviderOperation> batch = new ArrayList<>();
            for (int i = 0; i < list.length(); i++) {
                JSONObject o = list.getJSONObject(i);
                String op = o.optString("op");
                Uri base = asAccount(table(o.optString("table")), account);
                long id = o.optLong("id", -1);
                ContentProviderOperation.Builder b;
                if (op.equals("insert")) {
                    b = ContentProviderOperation.newInsert(base).withValues(values(o.optJSONObject("values")));
                    if (o.has("event_ref")) b.withValueBackReference(CalendarContract.Reminders.EVENT_ID, o.getInt("event_ref"));
                } else if (op.equals("update")) {
                    b = ContentProviderOperation.newUpdate(ContentUris.withAppendedId(base, id)).withValues(values(o.optJSONObject("values")));
                } else if (id >= 0) {
                    b = ContentProviderOperation.newDelete(ContentUris.withAppendedId(base, id));
                } else if (o.has("event_id")) {
                    b = ContentProviderOperation.newDelete(base).withSelection("event_id = ?", new String[] {Long.toString(o.getLong("event_id"))});
                } else {
                    continue;
                }
                batch.add(b.build());
            }
            ContentProviderResult[] r = c.getContentResolver().applyBatch(CalendarContract.AUTHORITY, batch);
            JSONArray out = new JSONArray();
            for (ContentProviderResult x : r) out.put(x.uri != null ? ContentUris.parseId(x.uri) : (x.count != null ? x.count : 0));
            return out.toString();
        } catch (Exception e) {
            Log.w("PlentyCalendarStore", "changes couldn't be written: " + e.getClass().getSimpleName());
            try {
                return new JSONObject().put("error", e.getClass().getSimpleName()).toString();
            } catch (Exception ignored) {
                return "{\"error\":\"\"}";
            }
        }
    }

    /** Asks every account with calendars to sync now (Sync now, pull down to refresh). */
    public static void requestSync(Context c) {
        try {
            Bundle extras = new Bundle();
            extras.putBoolean(ContentResolver.SYNC_EXTRAS_MANUAL, true);
            extras.putBoolean(ContentResolver.SYNC_EXTRAS_EXPEDITED, true);
            for (android.accounts.Account a : android.accounts.AccountManager.get(c).getAccounts()) {
                if (ContentResolver.getIsSyncable(a, CalendarContract.AUTHORITY) > 0) {
                    ContentResolver.requestSync(a, CalendarContract.AUTHORITY, extras);
                }
            }
        } catch (Exception e) {
            Log.w("PlentyCalendarStore", "sync couldn't be asked for: " + e.getClass().getSimpleName());
        }
    }

    private static String text(String s) {
        return s == null ? "" : s;
    }
}
