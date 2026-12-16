package org.plentysoftware.shell;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.provider.Telephony;
import android.telephony.SmsManager;
import android.util.Base64;
import android.util.Log;

import androidx.core.content.FileProvider;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.Set;

/**
 * Sending texts and picture messages for the default texting app (docs/SHELL.md "Calls and texts"): Android's
 * SmsManager, with the sent and delivered answers coming back to {@link PlentySmsIn} and on to Rust. Picture
 * messages are built and read by the app's Rust (the MMS standard's bytes); this only hands the bytes to Android
 * through a file in the shell's cache folder. No logic here.
 */
public final class PlentySms {
    static final String TAG = "PlentySms";

    private PlentySms() {}

    @SuppressWarnings("deprecation")
    private static SmsManager manager(Context c, int sub) {
        if (Build.VERSION.SDK_INT >= 31) {
            SmsManager m = c.getSystemService(SmsManager.class);
            if (m == null) m = SmsManager.getDefault();
            return sub >= 0 ? m.createForSubscriptionId(sub) : m;
        }
        return sub >= 0 ? SmsManager.getSmsManagerForSubscriptionId(sub) : SmsManager.getDefault();
    }

    private static PendingIntent report(Context c, String action, String id, int part) {
        Intent i = new Intent(c, PlentySmsReport.class).setAction(action).putExtra("id", id).putExtra("part", part);
        int flags = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
        return PendingIntent.getBroadcast(c, (action + id + ":" + part).hashCode(), i, flags);
    }

    /**
     * Sends a text: {"address", "body", "sub" (subscription, -1 for the phone's choice), "id" (the app's own id for
     * the sent and delivered answers), "delivery" (ask for a delivery report)}. False when it couldn't be handed to
     * Android.
     */
    public static boolean send(Context c, String json) {
        try {
            JSONObject o = new JSONObject(json);
            SmsManager m = manager(c, o.optInt("sub", -1));
            String id = o.optString("id");
            ArrayList<String> parts = m.divideMessage(o.optString("body"));
            ArrayList<PendingIntent> sent = new ArrayList<>();
            ArrayList<PendingIntent> delivered = new ArrayList<>();
            for (int i = 0; i < parts.size(); i++) {
                sent.add(report(c, PlentySmsIn.SENT, id, i == parts.size() - 1 ? 1 : 0));
                delivered.add(o.optBoolean("delivery") ? report(c, PlentySmsIn.DELIVERED, id, i) : null);
            }
            m.sendMultipartTextMessage(o.optString("address"), null, parts, sent, delivered);
            return true;
        } catch (Exception e) {
            Log.w(TAG, "a text couldn't be sent: " + e.getClass().getSimpleName());
            return false;
        }
    }

    private static Uri file(Context c, String name) {
        File dir = new File(c.getCacheDir(), "plenty");
        if (!dir.exists() && !dir.mkdirs()) return null;
        File f = new File(dir, name);
        return FileProvider.getUriForFile(c, c.getPackageName() + ".plentyfiles", f);
    }

    private static void grantPhone(Context c, Uri u) {
        for (String p : new String[]{"com.android.phone", "com.android.mms.service"}) {
            try {
                c.grantUriPermission(p, u, Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
            } catch (Exception ignored) {
                // not on this phone
            }
        }
    }

    /** Sends a picture message: {"pdu" (base64 of an m-send-req), "sub", "id"}. */
    public static boolean sendMms(Context c, String json) {
        try {
            JSONObject o = new JSONObject(json);
            String id = o.optString("id");
            String name = "mms-out-" + id.replaceAll("[^A-Za-z0-9]", "") + ".pdu";
            File dir = new File(c.getCacheDir(), "plenty");
            if (!dir.exists() && !dir.mkdirs()) return false;
            try (FileOutputStream out = new FileOutputStream(new File(dir, name))) {
                out.write(Base64.decode(o.optString("pdu"), Base64.DEFAULT));
            }
            Uri u = file(c, name);
            if (u == null) return false;
            grantPhone(c, u);
            manager(c, o.optInt("sub", -1)).sendMultimediaMessage(c, u, null, null, report(c, PlentySmsIn.MMS_SENT, id, 0));
            return true;
        } catch (Exception e) {
            Log.w(TAG, "a picture message couldn't be sent: " + e.getClass().getSimpleName());
            return false;
        }
    }

    /** Fetches a picture message from the carrier: {"url", "sub", "id"}; the bytes come to Rust as "mms_downloaded". */
    public static boolean downloadMms(Context c, String json) {
        try {
            JSONObject o = new JSONObject(json);
            String id = o.optString("id");
            Uri u = file(c, "mms-in-" + id.replaceAll("[^A-Za-z0-9]", "") + ".pdu");
            if (u == null) return false;
            grantPhone(c, u);
            manager(c, o.optInt("sub", -1)).downloadMultimediaMessage(c, o.optString("url"), u, null,
                report(c, PlentySmsIn.MMS_DOWNLOADED, id, 0));
            return true;
        } catch (Exception e) {
            Log.w(TAG, "a picture message couldn't be fetched: " + e.getClass().getSimpleName());
            return false;
        }
    }

    /** The conversation (thread) for these numbers, made if new (a JSON list of numbers); -1 when not allowed. */
    public static long thread(Context c, String json) {
        try {
            JSONArray a = new JSONArray(json);
            Set<String> s = new HashSet<>();
            for (int i = 0; i < a.length(); i++) s.add(a.optString(i));
            return Telephony.Threads.getOrCreateThreadId(c, s);
        } catch (Exception e) {
            return -1;
        }
    }
}
