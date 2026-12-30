package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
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
import java.util.Set;

/**
 * Alarms (docs/SHELL.md "Alarms and ringing"). The app's Rust plans its rings (plenty_shell::alarm); this keeps the
 * plan in device-protected storage, sets each ring with Android's alarm clock, and when one fires starts the ringing
 * service straight away (before telling Rust, so a ring never waits on the app). After a restart (also before the
 * first unlock), a clock or time-zone change and an update, it sets every ring again from the plan file alone. Every
 * event goes to the app's Rust "alarm" hook. Not final: an app that must keep an older receiver name (Clock's
 * AlarmReceiver) declares a one-line subclass.
 */
public class PlentyAlarm extends BroadcastReceiver {
    static final String TAG = "PlentyAlarm";
    static final String RING = "org.plentysoftware.shell.RING";
    static final String FILE = "plenty_rings.json";
    static final String DUE = "org.plentysoftware.shell.DUE";
    static final String DUE_FILE = "plenty_due.json";
    /** A ring a little late after a restart still rings; one longer gone is "missed". */
    static final long GRACE = 5 * 60_000L;
    private static final Object LOCK = new Object();

    private static native void event(Context context, String kind, String id, long n);

    /** Hands an event to the app's Rust; never throws (a ring has already started by then). */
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
        if (action == null) return;
        switch (action) {
            case Intent.ACTION_LOCKED_BOOT_COMPLETED: reset(c, "locked_boot"); break;
            case Intent.ACTION_BOOT_COMPLETED: reset(c, "boot"); break;
            case Intent.ACTION_TIME_CHANGED: reset(c, "time"); break;
            case Intent.ACTION_TIMEZONE_CHANGED: reset(c, "zone"); break;
            case Intent.ACTION_MY_PACKAGE_REPLACED: reset(c, "update"); break;
            case "android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED": reset(c, "exact"); break;
            case DUE: due(c, intent); break;
            default: fired(c, intent);
        }
    }

    /** A quiet wake-up came: out of the list, then to the app. */
    private static void due(Context c, Intent intent) {
        String id = intent.getStringExtra("id");
        if (id == null || id.isEmpty()) return;
        boolean was = false;
        synchronized (LOCK) {
            JSONArray all = readArray(c, DUE_FILE, "due");
            JSONArray keep = new JSONArray();
            for (int i = 0; i < all.length(); i++) {
                JSONObject d = all.optJSONObject(i);
                if (d == null) continue;
                if (id.equals(d.optString("id"))) was = true;
                else keep.put(d);
            }
            if (was) writeArray(c, DUE_FILE, "due", keep);
        }
        if (was) tell(c, "due", id, 0);
    }

    /** A ring went off (also one an older version of the app set, with its id as the "id" extra). */
    private static void fired(Context c, Intent intent) {
        String id = intent.getStringExtra("id");
        if (id == null && intent.getData() != null) id = intent.getData().getSchemeSpecificPart();
        if (id == null || id.isEmpty()) return;
        JSONObject ring = null;
        synchronized (LOCK) {
            JSONArray rings = read(c);
            JSONArray keep = new JSONArray();
            for (int i = 0; i < rings.length(); i++) {
                JSONObject r = rings.optJSONObject(i);
                if (r == null) continue;
                if (id.equals(r.optString("id"))) ring = r;
                else keep.put(r);
            }
            if (ring != null) {
                // ringing first, then the plan
                PlentyRing.start(c, ring.toString());
                write(c, keep);
            }
        }
        if (ring == null) {
            Log.i(TAG, "a ring that's no longer planned went off: nothing rings");
            return;
        }
        tell(c, "fired", id, 0);
    }

    /** Sets every ring again from the plan; tells the app about those whose time went by while the phone was off. */
    private static void reset(Context c, String why) {
        List<JSONObject> missed = new ArrayList<>();
        synchronized (LOCK) {
            long now = System.currentTimeMillis();
            JSONArray rings = read(c);
            JSONArray keep = new JSONArray();
            for (int i = 0; i < rings.length(); i++) {
                JSONObject r = rings.optJSONObject(i);
                if (r == null || r.optString("id").isEmpty()) continue;
                if (r.optLong("at") > now - GRACE) keep.put(r);
                else missed.add(r);
            }
            if (!missed.isEmpty()) write(c, keep);
            for (int i = 0; i < keep.length(); i++) setOne(c, keep.optJSONObject(i));
            Log.i(TAG, "rings set again (" + why + "): " + keep.length() + ", missed " + missed.size());
        }
        List<String> late = new ArrayList<>();
        synchronized (LOCK) {
            long now = System.currentTimeMillis();
            JSONArray all = readArray(c, DUE_FILE, "due");
            JSONArray keep = new JSONArray();
            for (int i = 0; i < all.length(); i++) {
                JSONObject d = all.optJSONObject(i);
                if (d == null || d.optString("id").isEmpty()) continue;
                long at = d.optLong("at");
                if (at > now) keep.put(d);
                else if (at > now - GRACE) late.add(d.optString("id"));
            }
            if (keep.length() != all.length()) writeArray(c, DUE_FILE, "due", keep);
            for (int i = 0; i < keep.length(); i++) setDue(c, keep.optJSONObject(i));
        }
        for (JSONObject r : missed) tell(c, "missed", r.optString("id"), r.optLong("at"));
        for (String id : late) tell(c, "due", id, 0);
        tell(c, "reset", why, 0);
    }

    // ---------------------------------------------------------------- from Rust

    /** The whole plan: sets each ring, takes away the ones no longer in it. */
    public static void replace(Context c, String json) {
        synchronized (LOCK) {
            Set<String> before = ids(read(c));
            JSONArray rings;
            try {
                rings = new JSONObject(json).optJSONArray("rings");
            } catch (Exception e) {
                rings = null;
            }
            if (rings == null) rings = new JSONArray();
            long now = System.currentTimeMillis();
            JSONArray keep = new JSONArray();
            for (int i = 0; i < rings.length(); i++) {
                JSONObject r = rings.optJSONObject(i);
                if (r != null && !r.optString("id").isEmpty() && r.optLong("at") > now - GRACE) keep.put(r);
            }
            write(c, keep);
            Set<String> after = ids(keep);
            for (String id : before) if (!after.contains(id)) cancelOne(c, id);
            for (int i = 0; i < keep.length(); i++) setOne(c, keep.optJSONObject(i));
        }
    }

    /** Every quiet wake-up: sets each, takes away the ones no longer listed. */
    public static void replaceDue(Context c, String json) {
        synchronized (LOCK) {
            Set<String> before = ids(readArray(c, DUE_FILE, "due"));
            JSONArray all;
            try {
                all = new JSONObject(json).optJSONArray("due");
            } catch (Exception e) {
                all = null;
            }
            if (all == null) all = new JSONArray();
            long now = System.currentTimeMillis();
            JSONArray keep = new JSONArray();
            for (int i = 0; i < all.length(); i++) {
                JSONObject d = all.optJSONObject(i);
                if (d != null && !d.optString("id").isEmpty() && d.optLong("at") > now - GRACE) keep.put(d);
            }
            writeArray(c, DUE_FILE, "due", keep);
            Set<String> after = ids(keep);
            AlarmManager am = c.getSystemService(AlarmManager.class);
            for (String id : before) {
                if (after.contains(id)) continue;
                PendingIntent p = dueIntent(c, id);
                if (am != null) am.cancel(p);
                p.cancel();
            }
            for (int i = 0; i < keep.length(); i++) setDue(c, keep.optJSONObject(i));
        }
    }

    // canScheduleExactAlarms() is tested just before (with a fallback to an inexact alarm); kept in case Lint reads only the manifest
    @SuppressLint("MissingPermission")
    private static void setDue(Context c, JSONObject d) {
        if (d == null) return;
        String id = d.optString("id");
        long at = Math.max(d.optLong("at"), System.currentTimeMillis() + 1000);
        AlarmManager am = c.getSystemService(AlarmManager.class);
        if (am == null || id.isEmpty()) return;
        PendingIntent p = dueIntent(c, id);
        try {
            if (Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, p);
            else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, p);
        } catch (SecurityException e) {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, p);
        }
    }

    private static PendingIntent dueIntent(Context c, String id) {
        Intent i = new Intent(DUE).setComponent(PlentyParts.find(c, PlentyAlarm.class, PlentyParts.RECEIVER))
            .setData(Uri.fromParts("plentydue", id, null)).putExtra("id", id);
        return PendingIntent.getBroadcast(c, 0, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** One ring, replacing any with its id. */
    public static void set(Context c, String json) {
        synchronized (LOCK) {
            JSONObject ring;
            try {
                ring = new JSONObject(json);
            } catch (Exception e) {
                return;
            }
            String id = ring.optString("id");
            if (id.isEmpty()) return;
            JSONArray rings = read(c);
            JSONArray keep = new JSONArray();
            for (int i = 0; i < rings.length(); i++) {
                JSONObject r = rings.optJSONObject(i);
                if (r != null && !id.equals(r.optString("id"))) keep.put(r);
            }
            keep.put(ring);
            write(c, keep);
            setOne(c, ring);
        }
    }

    /** Takes a ring away. */
    public static void cancel(Context c, String id) {
        synchronized (LOCK) {
            JSONArray rings = read(c);
            JSONArray keep = new JSONArray();
            for (int i = 0; i < rings.length(); i++) {
                JSONObject r = rings.optJSONObject(i);
                if (r != null && !id.equals(r.optString("id"))) keep.put(r);
            }
            write(c, keep);
            cancelOne(c, id);
        }
    }

    /** Whether Android lets the app ring on the minute. */
    public static boolean canExact(Context c) {
        if (Build.VERSION.SDK_INT < 31) return true;
        AlarmManager am = c.getSystemService(AlarmManager.class);
        return am != null && am.canScheduleExactAlarms();
    }

    /** When the phone's next alarm clock rings, if it's this app's; else 0. */
    public static long nextShown(Context c) {
        AlarmManager am = c.getSystemService(AlarmManager.class);
        AlarmManager.AlarmClockInfo next = am == null ? null : am.getNextAlarmClock();
        if (next == null) return 0;
        PendingIntent show = next.getShowIntent();
        if (show == null || !c.getPackageName().equals(show.getCreatorPackage())) return 0;
        return next.getTriggerTime();
    }

    // ---------------------------------------------------------------- Android's alarm clock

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
            if (Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()) am.setAlarmClock(new AlarmManager.AlarmClockInfo(at, show(c, r.optString("open"))), fire);
            else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, fire);
        } catch (SecurityException e) {
            // exact alarms taken away in the meantime: as close as Android allows
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, fire);
        }
    }

    private static void cancelOne(Context c, String id) {
        AlarmManager am = c.getSystemService(AlarmManager.class);
        PendingIntent fire = fire(c, id);
        if (am != null) am.cancel(fire);
        fire.cancel();
    }

    /** The firing: to this receiver (or the app's stub of it), told apart by the ring's id. */
    private static PendingIntent fire(Context c, String id) {
        Intent i = new Intent(RING).setComponent(PlentyParts.find(c, PlentyAlarm.class, PlentyParts.RECEIVER))
            .setData(Uri.fromParts("plentyring", id, null)).putExtra("id", id);
        return PendingIntent.getBroadcast(c, 0, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** What the status bar's alarm opens: the app, at its place. */
    private static PendingIntent show(Context c, String place) {
        Intent o = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
        if (o == null) o = new Intent();
        if (place != null && !place.isEmpty()) o.putExtra("plenty_open", place);
        return PendingIntent.getActivity(c, 0x504c41, o, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    // ---------------------------------------------------------------- the plan file

    static Context device(Context c) {
        Context app = c.getApplicationContext() != null ? c.getApplicationContext() : c;
        return app.isDeviceProtectedStorage() ? app : app.createDeviceProtectedStorageContext();
    }

    private static File file(Context c) {
        return new File(device(c).getFilesDir(), FILE);
    }

    /** The planned rings; empty when there's no plan or it can't be read. */
    static JSONArray read(Context c) {
        try {
            File f = file(c);
            if (!f.exists()) return new JSONArray();
            String text = new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8);
            JSONArray a = new JSONObject(text).optJSONArray("rings");
            return a != null ? a : new JSONArray();
        } catch (Exception e) {
            Log.w(TAG, "the plan couldn't be read", e);
            return new JSONArray();
        }
    }

    /** Writes the plan whole: a new file first, then put in place. */
    private static void write(Context c, JSONArray rings) {
        try {
            File f = file(c);
            File dir = f.getParentFile();
            if (dir != null && !dir.exists()) dir.mkdirs();
            File tmp = new File(dir, FILE + ".plenty-new");
            try (FileOutputStream out = new FileOutputStream(tmp)) {
                out.write(new JSONObject().put("rings", rings).toString().getBytes(StandardCharsets.UTF_8));
                out.getFD().sync();
            }
            if (!tmp.renameTo(f)) Log.w(TAG, "the plan couldn't be put in place");
        } catch (Exception e) {
            Log.w(TAG, "the plan couldn't be written", e);
        }
    }

    /** A list in a small file of its own beside the plan (the quiet wake-ups). */
    static JSONArray readArray(Context c, String name, String key) {
        try {
            File f = new File(device(c).getFilesDir(), name);
            if (!f.exists()) return new JSONArray();
            String text = new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8);
            JSONArray a = new JSONObject(text).optJSONArray(key);
            return a != null ? a : new JSONArray();
        } catch (Exception e) {
            return new JSONArray();
        }
    }

    static void writeArray(Context c, String name, String key, JSONArray list) {
        try {
            File f = new File(device(c).getFilesDir(), name);
            File dir = f.getParentFile();
            if (dir != null && !dir.exists()) dir.mkdirs();
            File tmp = new File(dir, name + ".plenty-new");
            try (FileOutputStream out = new FileOutputStream(tmp)) {
                out.write(new JSONObject().put(key, list).toString().getBytes(StandardCharsets.UTF_8));
                out.getFD().sync();
            }
            if (!tmp.renameTo(f)) Log.w(TAG, "a list couldn't be put in place");
        } catch (Exception e) {
            Log.w(TAG, "a list couldn't be written", e);
        }
    }

    private static Set<String> ids(JSONArray rings) {
        Set<String> out = new HashSet<>();
        for (int i = 0; i < rings.length(); i++) {
            JSONObject r = rings.optJSONObject(i);
            if (r != null) out.add(r.optString("id"));
        }
        return out;
    }
}
