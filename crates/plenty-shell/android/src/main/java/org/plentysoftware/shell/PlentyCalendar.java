package org.plentysoftware.shell;

import android.content.ContentUris;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.provider.CalendarContract;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Reading the phone's calendars, read-only (docs/SHELL.md "Calendar reading"): the calendars, and the events (each
 * time a repeating one happens) between two times, as JSON lists for plenty_shell::calendar. Declined events are
 * left out. No logic here; nothing is kept, and nothing read goes to the log.
 */
public final class PlentyCalendar {
    private PlentyCalendar() {}

    private static final int MAX = 2000;

    public static String calendars(Context c) {
        JSONArray out = new JSONArray();
        String[] cols = {
            CalendarContract.Calendars._ID, CalendarContract.Calendars.CALENDAR_DISPLAY_NAME,
            CalendarContract.Calendars.ACCOUNT_NAME, CalendarContract.Calendars.CALENDAR_COLOR,
            CalendarContract.Calendars.VISIBLE,
        };
        try (Cursor cur = c.getContentResolver().query(CalendarContract.Calendars.CONTENT_URI, cols, null, null, null)) {
            while (cur != null && cur.moveToNext() && out.length() < MAX) {
                out.put(new JSONObject()
                    .put("id", cur.getLong(0))
                    .put("name", text(cur.getString(1)))
                    .put("account", text(cur.getString(2)))
                    .put("colour", cur.getInt(3) & 0xFFFFFF)
                    .put("visible", cur.getInt(4) == 1));
            }
        } catch (Exception e) {
            // no permission, or no calendar store on this phone
            Log.w("PlentyCalendar", "the calendars couldn't be read: " + e.getClass().getSimpleName());
        }
        return out.toString();
    }

    /** Events between `from` and `to` (ms) in `calendar`, or in every shown calendar when it's -1. */
    public static String events(Context c, long from, long to, long calendar) {
        JSONArray out = new JSONArray();
        Uri.Builder b = CalendarContract.Instances.CONTENT_URI.buildUpon();
        ContentUris.appendId(b, from);
        ContentUris.appendId(b, to);
        String[] cols = {
            CalendarContract.Instances.EVENT_ID, CalendarContract.Instances.CALENDAR_ID,
            CalendarContract.Instances.TITLE, CalendarContract.Instances.BEGIN, CalendarContract.Instances.END,
            CalendarContract.Instances.ALL_DAY,
        };
        String where = CalendarContract.Instances.SELF_ATTENDEE_STATUS + " != "
            + CalendarContract.Attendees.ATTENDEE_STATUS_DECLINED + " AND "
            + (calendar >= 0 ? CalendarContract.Instances.CALENDAR_ID + " = ?" : CalendarContract.Instances.VISIBLE + " = 1");
        String[] args = calendar >= 0 ? new String[] {Long.toString(calendar)} : null;
        try (Cursor cur = c.getContentResolver().query(b.build(), cols, where, args,
            CalendarContract.Instances.BEGIN + " ASC")) {
            while (cur != null && cur.moveToNext() && out.length() < MAX) {
                out.put(new JSONObject()
                    .put("id", cur.getLong(0))
                    .put("calendar", cur.getLong(1))
                    .put("title", text(cur.getString(2)))
                    .put("begin", cur.getLong(3))
                    .put("end", cur.getLong(4))
                    .put("all_day", cur.getInt(5) == 1));
            }
        } catch (Exception e) {
            Log.w("PlentyCalendar", "the events couldn't be read: " + e.getClass().getSimpleName());
        }
        return out.toString();
    }

    private static String text(String s) {
        return s == null ? "" : s.trim();
    }
}
