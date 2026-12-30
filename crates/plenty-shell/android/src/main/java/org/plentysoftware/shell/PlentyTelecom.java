package org.plentysoftware.shell;

import androidx.annotation.RequiresApi;

import android.annotation.SuppressLint;
import android.app.role.RoleManager;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.BlockedNumberContract;
import android.provider.CallLog;
import android.provider.Settings;
import android.provider.Telephony;
import android.telecom.PhoneAccount;
import android.telecom.PhoneAccountHandle;
import android.telecom.TelecomManager;
import android.telephony.TelephonyManager;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.List;

/**
 * The phone's calls for Plenty Talk and Plenty Phone (docs/SHELL.md "Calls and texts"): every event from the in-call
 * service, the call-screening service, the texting receivers, the roles request and the family's private contacts
 * goes to the app's Rust as one kind and one JSON text, and comes back as an answer (JSON, or empty). The rest are
 * Android's own calls passed straight through: placing a call, the call log, SIMs, voicemail's number, blocked
 * numbers and the default apps. No logic and no words here: the words on notifications come from Rust.
 */
public final class PlentyTelecom {
    static final String TAG = "PlentyTelecom";

    private PlentyTelecom() {}

    private static native String event(Context context, String kind, String json);

    /** Hands an event to the app's Rust and gives its answer ("" when it has none or couldn't be reached). */
    static String tell(Context c, String kind, String json) {
        try {
            PlentyRust.load(c);
            String a = event(c.getApplicationContext() != null ? c.getApplicationContext() : c, kind, json == null ? "" : json);
            return a == null ? "" : a;
        } catch (Throwable t) {
            Log.w(TAG, "an event couldn't reach Rust: " + kind, t);
            return "";
        }
    }

    static JSONObject answer(Context c, String kind, String json) {
        String a = tell(c, kind, json);
        if (a.isEmpty()) return new JSONObject();
        try {
            return new JSONObject(a);
        } catch (Exception e) {
            return new JSONObject();
        }
    }

    // ---------------------------------------------------------------- roles and default apps

    /** Whether this app is the phone's default phone app. */
    public static boolean isDialer(Context c) {
        if (Build.VERSION.SDK_INT >= 29 && held(c, RoleManager.ROLE_DIALER)) return true;
        TelecomManager tm = c.getSystemService(TelecomManager.class);
        return tm != null && c.getPackageName().equals(tm.getDefaultDialerPackage());
    }

    /** Whether this app is the phone's default texting app. */
    public static boolean isSms(Context c) {
        // Android 10 and newer keep the default texting app as a role: Telephony's getDefaultSmsPackage can say
        // nobody while the role is held (Plenty Talk's banner stayed after the role was given, Pixel, 18 Dec 2026)
        if (Build.VERSION.SDK_INT >= 29 && held(c, RoleManager.ROLE_SMS)) return true;
        return c.getPackageName().equals(Telephony.Sms.getDefaultSmsPackage(c));
    }

    /** Whether this app holds a role (Android 10 and newer). */
    @RequiresApi(29)
    private static boolean held(Context c, String role) {
        try {
            RoleManager rm = c.getSystemService(RoleManager.class);
            return rm != null && rm.isRoleAvailable(role) && rm.isRoleHeld(role);
        } catch (Exception e) {
            return false;
        }
    }

    /** Whether Android has the role at all on this phone (a tablet without a phone may not). */
    public static boolean roleAvailable(Context c, String role) {
        if (Build.VERSION.SDK_INT < 29) return true;
        RoleManager rm = c.getSystemService(RoleManager.class);
        return rm != null && rm.isRoleAvailable(role);
    }

    /** Opens Android's Default apps page (the help when Android said no). */
    public static void openDefaultApps(Context c) {
        try {
            Intent i = new Intent(Settings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            c.startActivity(i);
        } catch (Exception e) {
            c.startActivity(new Intent(Settings.ACTION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        }
    }

    /** Asks for a role ("dialer" or "sms") through PlentyRoles; the answer comes to Rust as event "role". */
    public static void askRole(Context c, String role) {
        c.startActivity(new Intent(c, PlentyRoles.class).putExtra("role", role).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }

    // ---------------------------------------------------------------- placing calls, SIMs, voicemail

    private static PhoneAccountHandle handle(Context c, String sim) {
        if (sim == null || sim.isEmpty()) return null;
        TelecomManager tm = c.getSystemService(TelecomManager.class);
        if (tm == null) return null;
        try {
            @SuppressLint("MissingPermission")
            List<PhoneAccountHandle> all = tm.getCallCapablePhoneAccounts();
            for (PhoneAccountHandle h : all) if (sim.equals(h.getId())) return h;
        } catch (SecurityException e) {
            Log.w(TAG, "no phone permission for SIMs");
        }
        return null;
    }

    /** Places a call (tel: number) on a SIM (its account id, or "" for the phone's choice). False when not allowed. */
    @SuppressLint("MissingPermission")
    public static boolean placeCall(Context c, String number, String sim) {
        TelecomManager tm = c.getSystemService(TelecomManager.class);
        if (tm == null) return false;
        Bundle extras = new Bundle();
        PhoneAccountHandle h = handle(c, sim);
        if (h != null) extras.putParcelable(TelecomManager.EXTRA_PHONE_ACCOUNT_HANDLE, h);
        try {
            // "voicemail:": the phone's own voicemail, its number found by Android (the carrier may not tell apps)
            Uri to = "voicemail:".equals(number) ? Uri.fromParts("voicemail", "", null) : Uri.fromParts("tel", number, null);
            tm.placeCall(to, extras);
            PlentyEmergency.calling(c, number);
            return true;
        } catch (SecurityException e) {
            Log.w(TAG, "a call couldn't be placed: no permission");
            return false;
        }
    }

    /** The SIMs: [{"id", "label", "number"}] (empty without permission). */
    @SuppressLint("MissingPermission")
    public static String sims(Context c) {
        JSONArray out = new JSONArray();
        TelecomManager tm = c.getSystemService(TelecomManager.class);
        if (tm == null) return out.toString();
        try {
            for (PhoneAccountHandle h : tm.getCallCapablePhoneAccounts()) {
                PhoneAccount a = tm.getPhoneAccount(h);
                JSONObject o = new JSONObject().put("id", h.getId());
                o.put("label", a != null && a.getLabel() != null ? a.getLabel().toString() : "");
                o.put("number", a != null && a.getAddress() != null ? a.getAddress().getSchemeSpecificPart() : "");
                o.put("sub", subscriptionOf(c, h));
                out.put(o);
            }
        } catch (Exception e) {
            Log.w(TAG, "SIMs couldn't be read: " + e.getClass().getSimpleName());
        }
        return out.toString();
    }

    /**
     * A phone account's SIM subscription id (Plenty Core 0.35.1, C-T2), what SmsManager sends with, or -1 when Android
     * doesn't say (before Android 11, or without the permission to ask): texts then go with the phone's choice.
     */
    @SuppressLint("MissingPermission")
    static int subscriptionOf(Context c, PhoneAccountHandle h) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return -1;
        try {
            TelephonyManager t = c.getSystemService(TelephonyManager.class);
            int sub = t == null ? -1 : t.getSubscriptionId(h);
            return sub < 0 ? -1 : sub;
        } catch (Exception e) {
            return -1;
        }
    }

    /** The voicemail number the carrier gives, or "". */
    @SuppressLint("MissingPermission")
    public static String voicemailNumber(Context c) {
        try {
            TelephonyManager t = c.getSystemService(TelephonyManager.class);
            String n = t == null ? null : t.getVoiceMailNumber();
            return n == null ? "" : n;
        } catch (Exception e) {
            return "";
        }
    }

    /**
     * Asks the carrier's voicemail app to fetch a voicemail's recording that isn't on the phone yet
     * (VoicemailContract.ACTION_FETCH_VOICEMAIL, as 0.20.4's Talk did). False when it couldn't be asked.
     */
    public static boolean fetchVoicemail(Context c, String uri) {
        try {
            c.sendBroadcast(new Intent(android.provider.VoicemailContract.ACTION_FETCH_VOICEMAIL, Uri.parse(uri)));
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** The carrier's name, or "". */
    public static String carrier(Context c) {
        TelephonyManager t = c.getSystemService(TelephonyManager.class);
        CharSequence n = t == null ? null : t.getNetworkOperatorName();
        return n == null ? "" : n.toString();
    }

    /** The country of the SIM (ISO, lower case), or "". */
    public static String simCountry(Context c) {
        TelephonyManager t = c.getSystemService(TelephonyManager.class);
        String n = t == null ? null : t.getSimCountryIso();
        return n == null ? "" : n;
    }

    /** Tells Android the missed calls were seen (clears its badge). */
    @SuppressLint("MissingPermission")
    public static void missedSeen(Context c) {
        try {
            TelecomManager tm = c.getSystemService(TelecomManager.class);
            if (tm != null) tm.cancelMissedCallsNotification();
        } catch (Exception e) {
            Log.w(TAG, "missed calls couldn't be marked seen");
        }
    }

    // ---------------------------------------------------------------- the call log

    /** The newest calls, at most max: [{"id","number","name","type","start","duration","sim","new"}]. */
    public static String callLog(Context c, int max) {
        JSONArray out = new JSONArray();
        String[] cols = {CallLog.Calls._ID, CallLog.Calls.NUMBER, CallLog.Calls.CACHED_NAME, CallLog.Calls.TYPE,
            CallLog.Calls.DATE, CallLog.Calls.DURATION, CallLog.Calls.PHONE_ACCOUNT_ID, CallLog.Calls.NEW};
        try (Cursor cur = c.getContentResolver().query(CallLog.Calls.CONTENT_URI, cols, null, null, CallLog.Calls.DATE + " DESC")) {
            while (cur != null && cur.moveToNext() && out.length() < max) {
                out.put(new JSONObject()
                    .put("id", String.valueOf(cur.getLong(0)))
                    .put("number", cur.getString(1) == null ? "" : cur.getString(1))
                    .put("name", cur.getString(2) == null ? "" : cur.getString(2))
                    .put("type", cur.getInt(3))
                    .put("start", cur.getLong(4))
                    .put("duration", cur.getLong(5))
                    .put("sim", cur.getString(6) == null ? "" : cur.getString(6))
                    .put("new", cur.getInt(7) == 1));
            }
        } catch (Exception e) {
            Log.w(TAG, "the call log couldn't be read: " + e.getClass().getSimpleName());
        }
        return out.toString();
    }

    /** Adds a call to the call log (a backup or another device's call): its new id, or "" when not allowed. */
    public static String addCall(Context c, String json) {
        try {
            JSONObject o = new JSONObject(json);
            ContentValues v = new ContentValues();
            v.put(CallLog.Calls.NUMBER, o.optString("number"));
            v.put(CallLog.Calls.TYPE, o.optInt("type", CallLog.Calls.INCOMING_TYPE));
            v.put(CallLog.Calls.DATE, o.optLong("start"));
            v.put(CallLog.Calls.DURATION, o.optLong("duration"));
            v.put(CallLog.Calls.NEW, 0);
            Uri u = c.getContentResolver().insert(CallLog.Calls.CONTENT_URI, v);
            return u == null ? "" : u.getLastPathSegment();
        } catch (Exception e) {
            Log.w(TAG, "a call couldn't be added: " + e.getClass().getSimpleName());
            return "";
        }
    }

    /**
     * Adds many calls to the call log at once (Plenty Core 0.34.6): [{number, type, start, duration}…] in, and each
     * one's row id out, in the same order, as a JSON list: the new row's id, the id of the row already there for a
     * call already in the log (the same digits, type and second), or "" for an entry that wasn't a call. Null when
     * the app may not write the call log. One batch of up to 500 at a time; counts are logged, never numbers.
     */
    public static String addCalls(Context c, String json) {
        try {
            JSONArray a = new JSONArray(json);
            java.util.Map<String, String> have = new java.util.HashMap<>();
            try (Cursor q = c.getContentResolver().query(CallLog.Calls.CONTENT_URI,
                    new String[] {CallLog.Calls._ID, CallLog.Calls.NUMBER, CallLog.Calls.TYPE, CallLog.Calls.DATE},
                    null, null, null)) {
                while (q != null && q.moveToNext()) {
                    have.put(callKey(q.getString(1), q.getInt(2), q.getLong(3)), String.valueOf(q.getLong(0)));
                }
            }
            String[] ids = new String[a.length()];
            String[] keys = new String[a.length()];
            java.util.ArrayList<Integer> at = new java.util.ArrayList<>();
            java.util.ArrayList<android.content.ContentProviderOperation> ops = new java.util.ArrayList<>();
            java.util.Set<String> adding = new java.util.HashSet<>();
            for (int i = 0; i < a.length(); i++) {
                ids[i] = "";
                JSONObject o = a.optJSONObject(i);
                if (o == null) continue;
                String number = o.optString("number");
                int type = o.optInt("type", CallLog.Calls.INCOMING_TYPE);
                long start = o.optLong("start");
                String key = callKey(number, type, start);
                keys[i] = key;
                if (have.containsKey(key) || !adding.add(key)) continue;
                ops.add(android.content.ContentProviderOperation.newInsert(CallLog.Calls.CONTENT_URI)
                        .withValue(CallLog.Calls.NUMBER, number)
                        .withValue(CallLog.Calls.TYPE, type)
                        .withValue(CallLog.Calls.DATE, start)
                        .withValue(CallLog.Calls.DURATION, o.optLong("duration"))
                        .withValue(CallLog.Calls.NEW, 0)
                        .build());
                at.add(i);
            }
            int added = 0;
            for (int from = 0; from < ops.size(); from += 500) {
                int to = Math.min(ops.size(), from + 500);
                android.content.ContentProviderResult[] r = c.getContentResolver().applyBatch(CallLog.AUTHORITY,
                        new java.util.ArrayList<>(ops.subList(from, to)));
                for (int n = 0; n < r.length && from + n < to; n++) {
                    if (r[n].uri == null) continue;
                    int i = at.get(from + n);
                    have.put(keys[i], r[n].uri.getLastPathSegment());
                    added++;
                }
            }
            for (int i = 0; i < ids.length; i++) {
                if (keys[i] != null && have.containsKey(keys[i])) ids[i] = have.get(keys[i]);
            }
            Log.i(TAG, "calls added: " + added + " of " + a.length());
            return new JSONArray(java.util.Arrays.asList(ids)).toString();
        } catch (SecurityException e) {
            Log.w(TAG, "calls couldn't be added: not allowed");
            return null;
        } catch (Exception e) {
            Log.w(TAG, "calls couldn't be added: " + e.getClass().getSimpleName());
            return null;
        }
    }

    /** A call's key for "already there": the number's digits, its type and the second it started. */
    static String callKey(String number, int type, long start) {
        String digits = number == null ? "" : number.replaceAll("[^0-9+]", "");
        return digits + "|" + type + "|" + (start / 1000);
    }

    /** Deletes calls by id (comma separated): how many went. */
    public static int deleteCalls(Context c, String ids) {
        try {
            String[] list = ids.split(",");
            StringBuilder q = new StringBuilder(CallLog.Calls._ID + " IN (");
            for (int i = 0; i < list.length; i++) q.append(i == 0 ? "?" : ",?");
            q.append(")");
            return c.getContentResolver().delete(CallLog.Calls.CONTENT_URI, q.toString(), list);
        } catch (Exception e) {
            Log.w(TAG, "calls couldn't be deleted: " + e.getClass().getSimpleName());
            return 0;
        }
    }

    /** Marks every new missed call as seen in the call log. */
    public static void markCallsSeen(Context c) {
        try {
            ContentValues v = new ContentValues();
            v.put(CallLog.Calls.NEW, 0);
            v.put(CallLog.Calls.IS_READ, 1);
            c.getContentResolver().update(CallLog.Calls.CONTENT_URI, v, CallLog.Calls.NEW + " = 1", null);
        } catch (Exception e) {
            Log.w(TAG, "calls couldn't be marked seen");
        }
    }

    // ---------------------------------------------------------------- blocked numbers (the default apps only)

    /** Android's blocked numbers: [number…], or null when this app may not read them (not the default app). */
    public static String blocked(Context c) {
        JSONArray out = new JSONArray();
        try {
            if (!BlockedNumberContract.canCurrentUserBlockNumbers(c)) return null;
            try (Cursor cur = c.getContentResolver().query(BlockedNumberContract.BlockedNumbers.CONTENT_URI,
                new String[]{BlockedNumberContract.BlockedNumbers.COLUMN_ORIGINAL_NUMBER}, null, null, null)) {
                while (cur != null && cur.moveToNext()) out.put(cur.getString(0));
            }
            return out.toString();
        } catch (Exception e) {
            return null;
        }
    }

    /** Blocks (or with on false unblocks) a number. False when not allowed. */
    public static boolean block(Context c, String number, boolean on) {
        try {
            if (on) {
                ContentValues v = new ContentValues();
                v.put(BlockedNumberContract.BlockedNumbers.COLUMN_ORIGINAL_NUMBER, number);
                c.getContentResolver().insert(BlockedNumberContract.BlockedNumbers.CONTENT_URI, v);
            } else {
                BlockedNumberContract.unblock(c, number);
            }
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** Whether Android has this number blocked. */
    public static boolean isBlocked(Context c, String number) {
        try {
            return BlockedNumberContract.isBlocked(c, number);
        } catch (Exception e) {
            return false;
        }
    }
}
