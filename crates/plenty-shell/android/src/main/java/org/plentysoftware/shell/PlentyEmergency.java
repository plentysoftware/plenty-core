package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.content.Context;
import android.content.SharedPreferences;
import android.os.Build;
import android.telephony.PhoneNumberUtils;
import android.telephony.TelephonyManager;
import android.telephony.emergency.EmergencyNumber;
import android.util.Log;

import org.json.JSONArray;

import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Emergency numbers (Plenty Core 0.35.0, TALK-08; docs/SHELL.md "Emergency numbers"): 000, 112 and 106 always, and
 * what Android says for the SIM and the country it's in (TelephonyManager.getEmergencyNumberList on Android 10 and
 * later, isEmergencyNumber otherwise). The call-screening service never blocks, rejects or silences one, and for
 * 24 hours after a call to one it blocks and silences nothing (an emergency service may ring back from any number,
 * withheld included). The time of the last call to one is kept on this phone only. Numbers are never logged.
 */
public final class PlentyEmergency {
    static final String TAG = "PlentyEmergency";
    /** Always emergency numbers, whatever Android says: Australia's 000 and 106 (text relay), and 112. */
    static final String[] ALWAYS = {"000", "112", "106"};
    /** How long blocking and silencing pause after a call to an emergency number. */
    static final long PAUSE_MS = 24L * 60 * 60 * 1000;
    private static final String PREFS = "plenty_emergency";
    private static final String LAST = "last_call";

    private PlentyEmergency() {}

    /** Only the digits (and a leading +) of a number. */
    static String digits(String number) {
        if (number == null) return "";
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < number.length(); i++) {
            char ch = number.charAt(i);
            if ((ch >= '0' && ch <= '9') || (ch == '+' && b.length() == 0)) b.append(ch);
        }
        return b.toString();
    }

    /** Every emergency number known on this phone: the three always, then Android's for the SIM (a JSON list). */
    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    public static String numbers(Context c) {
        Set<String> all = new LinkedHashSet<>();
        for (String n : ALWAYS) all.add(n);
        if (Build.VERSION.SDK_INT >= 29 && c.checkSelfPermission(android.Manifest.permission.READ_PHONE_STATE) == android.content.pm.PackageManager.PERMISSION_GRANTED) {
            try {
                TelephonyManager t = c.getSystemService(TelephonyManager.class);
                Map<Integer, List<EmergencyNumber>> m = t == null ? null : t.getEmergencyNumberList();
                if (m != null) {
                    for (List<EmergencyNumber> l : m.values()) {
                        if (l == null) continue;
                        for (EmergencyNumber e : l) {
                            String d = e == null ? "" : digits(e.getNumber());
                            if (!d.isEmpty()) all.add(d);
                        }
                    }
                }
            } catch (Exception e) {
                // no permission (READ_PHONE_STATE), or no telephony: the three always, and isEmergency asks Android
                Log.i(TAG, "Android's emergency list couldn't be read: " + e.getClass().getSimpleName());
            }
        }
        JSONArray a = new JSONArray();
        for (String n : all) a.put(n);
        return a.toString();
    }

    /** Whether a number is an emergency number: one of the three, or Android says so for this SIM and country. */
    public static boolean isEmergency(Context c, String number) {
        String d = digits(number);
        if (d.isEmpty()) return false;
        for (String n : ALWAYS) if (n.equals(d)) return true;
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                TelephonyManager t = c.getSystemService(TelephonyManager.class);
                return t != null && t.isEmergencyNumber(d);
            }
            return legacyIsEmergency(d);
        } catch (Exception e) {
            return false;
        }
    }

    @SuppressWarnings("deprecation")
    private static boolean legacyIsEmergency(String d) {
        return PhoneNumberUtils.isEmergencyNumber(d);
    }

    /** A call is being made to `number`: remembers the time when it's an emergency number. */
    static void calling(Context c, String number) {
        if (!isEmergency(c, number)) return;
        try {
            prefs(c).edit().putLong(LAST, System.currentTimeMillis()).apply();
            Log.i(TAG, "a call to an emergency number: blocking and silencing pause for 24 hours");
        } catch (Exception e) {
            Log.w(TAG, "the emergency call's time couldn't be kept: " + e.getClass().getSimpleName());
        }
    }

    /** When the last call to an emergency number was made (ms since 1970), or 0. */
    public static long lastCall(Context c) {
        try {
            return prefs(c).getLong(LAST, 0L);
        } catch (Exception e) {
            return 0L;
        }
    }

    /** Whether blocking and silencing are paused now (a call to an emergency number in the last 24 hours). */
    public static boolean paused(Context c) {
        long last = lastCall(c);
        long now = System.currentTimeMillis();
        return last > 0 && now >= last && now - last < PAUSE_MS;
    }

    private static SharedPreferences prefs(Context c) {
        Context a = c.getApplicationContext() != null ? c.getApplicationContext() : c;
        Context store = a.createDeviceProtectedStorageContext();
        return store.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }
}
