package org.plentysoftware.shell;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.os.Build;
import android.util.Log;

import org.json.JSONArray;

import java.util.List;
import java.util.TreeSet;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Instant sync (Plenty Core 0.35.0, C1; docs/SHELL.md "Instant sync"): UnifiedPush's connector side, spoken
 * directly (no Google, no library). The app registers with a distributor on the phone (ntfy, the Plenty Connect
 * app, any UnifiedPush distributor) with its instance token; the distributor answers this receiver with the
 * endpoint (NEW_ENDPOINT), each ping (MESSAGE, acknowledged once Rust has taken it as this app's), UNREGISTERED or
 * REGISTRATION_FAILED. Each goes to the
 * app's Rust (plenty_shell::push), on one worker thread, with the token; Rust drops any whose token isn't the
 * app's. A ping has nothing in it: Rust starts a sync. No logic here.
 */
public class PlentyPush extends BroadcastReceiver {
    static final String TAG = "PlentyPush";
    static final String REGISTER = "org.unifiedpush.android.distributor.REGISTER";
    static final String UNREGISTER = "org.unifiedpush.android.distributor.UNREGISTER";
    static final String MESSAGE_ACK = "org.unifiedpush.android.distributor.MESSAGE_ACK";
    static final String NEW_ENDPOINT = "org.unifiedpush.android.connector.NEW_ENDPOINT";
    static final String MESSAGE = "org.unifiedpush.android.connector.MESSAGE";
    static final String UNREGISTERED = "org.unifiedpush.android.connector.UNREGISTERED";
    static final String FAILED = "org.unifiedpush.android.connector.REGISTRATION_FAILED";
    /** The action of the PendingIntent that tells the distributor which app is asking (the spec's "pi"). */
    static final String ID = "org.plentysoftware.shell.PUSH_ID";
    /** Which distributor this app registered with, for acknowledging pings (kept by register). */
    static final String PREFS = "plenty_push";

    private static final ExecutorService WORKER = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "plenty-push");
        t.setDaemon(true);
        return t;
    });

    private static native boolean event(Context context, String kind, String token, String value);

    @Override
    public void onReceive(Context context, Intent intent) {
        String action = intent.getAction();
        if (action == null) return;
        String kind;
        switch (action) {
            case NEW_ENDPOINT: kind = "endpoint"; break;
            case MESSAGE: kind = "message"; break;
            case UNREGISTERED: kind = "unregistered"; break;
            case FAILED: kind = "failed"; break;
            default: return;
        }
        String token = intent.getStringExtra("token");
        if (token == null) return;
        String value = "";
        if (NEW_ENDPOINT.equals(action)) value = intent.getStringExtra("endpoint");
        if (FAILED.equals(action)) value = intent.getStringExtra("reason");
        final String v = value == null ? "" : value;
        final String k = kind;
        Context app = context.getApplicationContext() != null ? context.getApplicationContext() : context;
        // acknowledged only once Rust has taken it as this app's (Plenty Core 0.35.3, the review of exported
        // components): the receiver is exported, so another app's made-up ping never makes this app broadcast
        final String messageId = MESSAGE.equals(action) ? intent.getStringExtra("id") : null;
        PendingResult pending = goAsync();
        try {
            WORKER.execute(() -> {
                try {
                    PlentyRust.load(app);
                    boolean mine = event(app, k, token, v);
                    if (mine && messageId != null) ack(app, token, messageId);
                } catch (Throwable t) {
                    Log.w(TAG, "a push message couldn't be handed on: " + t.getClass().getSimpleName());
                } finally {
                    pending.finish();
                }
            });
        } catch (Throwable t) {
            pending.finish();
        }
    }

    /** Tells the distributor the ping came (the spec's MESSAGE_ACK). */
    private static void ack(Context c, String token, String id) {
        try {
            String distributor = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString("distributor", null);
            if (distributor == null) return;
            c.sendBroadcast(new Intent(MESSAGE_ACK).setPackage(distributor).putExtra("token", token).putExtra("id", id));
        } catch (Exception e) {
            Log.w(TAG, "a ping couldn't be acknowledged: " + e.getClass().getSimpleName());
        }
    }

    /** Every UnifiedPush distributor on the phone (package names, this app left out), as a JSON list. */
    public static String distributors(Context c) {
        TreeSet<String> all = new TreeSet<>();
        try {
            PackageManager pm = c.getPackageManager();
            List<ResolveInfo> found = Build.VERSION.SDK_INT >= 33
                ? pm.queryBroadcastReceivers(new Intent(REGISTER), PackageManager.ResolveInfoFlags.of(0))
                : legacyQuery(pm);
            for (ResolveInfo r : found) {
                if (r.activityInfo == null) continue;
                String p = r.activityInfo.packageName;
                if (p != null && !p.equals(c.getPackageName())) all.add(p);
            }
        } catch (Exception e) {
            Log.w(TAG, "push apps couldn't be listed: " + e.getClass().getSimpleName());
        }
        JSONArray a = new JSONArray();
        for (String p : all) a.put(p);
        return a.toString();
    }

    @SuppressWarnings("deprecation")
    private static List<ResolveInfo> legacyQuery(PackageManager pm) {
        return pm.queryBroadcastReceivers(new Intent(REGISTER), 0);
    }

    private static PendingIntent id(Context c) {
        Intent i = new Intent(ID).setPackage(c.getPackageName());
        return PendingIntent.getBroadcast(c, 0, i, PendingIntent.FLAG_IMMUTABLE);
    }

    /** Registers with a distributor (the app's token, its package, the "pi" that proves it's this app). */
    public static boolean register(Context c, String distributor, String token, String name) {
        try {
            Intent i = new Intent(REGISTER).setPackage(distributor)
                .putExtra("token", token)
                .putExtra("application", c.getPackageName())
                .putExtra("pi", id(c))
                .putExtra("message", name == null ? "" : name)
                .putExtra("features", new String[] {"org.unifiedpush.android.distributor.feature.BYTES_MESSAGE"});
            c.sendBroadcast(i);
            c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString("distributor", distributor).apply();
            return true;
        } catch (Exception e) {
            Log.w(TAG, "couldn't register for instant sync: " + e.getClass().getSimpleName());
            return false;
        }
    }

    /** Stops listening. */
    public static boolean unregister(Context c, String distributor, String token) {
        try {
            c.sendBroadcast(new Intent(UNREGISTER).setPackage(distributor).putExtra("token", token).putExtra("pi", id(c)));
            return true;
        } catch (Exception e) {
            Log.w(TAG, "couldn't stop instant sync: " + e.getClass().getSimpleName());
            return false;
        }
    }
}
