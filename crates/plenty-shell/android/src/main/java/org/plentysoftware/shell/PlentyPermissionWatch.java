package org.plentysoftware.shell;

import android.app.Activity;
import android.app.AlarmManager;
import android.app.Application;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;
import android.util.Log;

/**
 * One permission at a time, and back to the app (Plenty Core 0.34.0, plan 3.1; docs/SHELL.md "Permissions"). The
 * checks Rust reads (whether a permission or a special switch is on, whether the app declares it, whether Android
 * would still ask), and the watch: while an Android page opened for one permission is in front, the permission is
 * checked every half second for up to two minutes. When it's allowed, the page the app opened is closed, the app is
 * brought back to the front, and, where Android won't let a background app come forward (it differs between Android
 * 14, 15 and 16), a quiet notification says "Allowed. Back to <App>". Back always returns. The words come from Rust;
 * which page and which check come from Rust too (plenty_shell::permission). No other logic here.
 *
 * A check is named by a key: "all:<permission>,<permission>" (every one the app declares is granted), "any:..." (one
 * is), "notifications", "allfiles", "media" (manage media), "alarms" (exact alarms), "fullscreen", "battery",
 * "overlay", "role:<Android's role name>", or "never" (Health Connect, whose answer comes another way).
 */
public final class PlentyPermissionWatch {
    private PlentyPermissionWatch() {}

    private static final String TAG = "PlentyPermission";
    private static final String PREFS = "plenty_permissions";
    private static final String CHANNEL = "plenty_permissions";
    private static final int NOTE = 0x504c4e;
    private static final long EVERY_MS = 500;
    private static final long FOR_MS = 120_000;

    // ------------------------------------------------------------------ checks

    /** Whether the check named by {@code key} passes now. */
    public static boolean granted(Context c, String key) {
        try {
            if (key == null) return false;
            if (key.startsWith("all:") || key.startsWith("any:")) {
                boolean any = key.startsWith("any:");
                boolean seen = false;
                for (String p : key.substring(4).split(",")) {
                    if (p.isEmpty() || !declared(c, p)) continue;
                    seen = true;
                    boolean has = c.checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED;
                    if (any && has) return true;
                    if (!any && !has) return false;
                }
                return seen && !any;
            }
            switch (key) {
                case "notifications": {
                    NotificationManager nm = c.getSystemService(NotificationManager.class);
                    return nm != null && nm.areNotificationsEnabled();
                }
                case "allfiles":
                    if (Build.VERSION.SDK_INT >= 30) return android.os.Environment.isExternalStorageManager();
                    return c.checkSelfPermission(android.Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED;
                case "media":
                    return Build.VERSION.SDK_INT < 31 || android.provider.MediaStore.canManageMedia(c);
                case "alarms": {
                    if (Build.VERSION.SDK_INT < 31) return true;
                    AlarmManager am = c.getSystemService(AlarmManager.class);
                    return am != null && am.canScheduleExactAlarms();
                }
                case "fullscreen": {
                    if (Build.VERSION.SDK_INT < 34) return true;
                    NotificationManager nm = c.getSystemService(NotificationManager.class);
                    return nm != null && nm.canUseFullScreenIntent();
                }
                case "battery": {
                    PowerManager pm = c.getSystemService(PowerManager.class);
                    return pm != null && pm.isIgnoringBatteryOptimizations(c.getPackageName());
                }
                case "overlay":
                    return android.provider.Settings.canDrawOverlays(c);
                case "never":
                    return false;
                default:
                    break;
            }
            if (key.startsWith("role:")) return holdsRole(c, key.substring(5));
        } catch (Throwable t) {
            Log.w(TAG, "a check failed: " + t.getClass().getSimpleName());
        }
        return false;
    }

    private static boolean holdsRole(Context c, String role) {
        if (Build.VERSION.SDK_INT >= 29) {
            android.app.role.RoleManager rm = c.getSystemService(android.app.role.RoleManager.class);
            return rm != null && rm.isRoleAvailable(role) && rm.isRoleHeld(role);
        }
        if ("android.app.role.SMS".equals(role)) {
            return c.getPackageName().equals(android.provider.Telephony.Sms.getDefaultSmsPackage(c));
        }
        if ("android.app.role.DIALER".equals(role)) {
            android.telecom.TelecomManager tm = c.getSystemService(android.telecom.TelecomManager.class);
            return tm != null && c.getPackageName().equals(tm.getDefaultDialerPackage());
        }
        return false;
    }

    /** Whether the phone has the role at all (Android 10 and newer; older phones always have both). */
    public static boolean roleAvailable(Context c, String role) {
        if (Build.VERSION.SDK_INT < 29) return true;
        try {
            android.app.role.RoleManager rm = c.getSystemService(android.app.role.RoleManager.class);
            return rm != null && rm.isRoleAvailable(role);
        } catch (Throwable t) {
            return false;
        }
    }

    /** Whether the app's manifest asks for {@code permission}. */
    public static boolean declared(Context c, String permission) {
        try {
            PackageInfo info = c.getPackageManager().getPackageInfo(c.getPackageName(), PackageManager.GET_PERMISSIONS);
            if (info.requestedPermissions == null) return false;
            for (String p : info.requestedPermissions) if (permission.equals(p)) return true;
        } catch (Throwable t) {
            Log.w(TAG, "the app's permissions couldn't be read: " + t.getClass().getSimpleName());
        }
        return false;
    }

    /** Whether Android's question for {@code permission} was shown by this app before. */
    public static boolean asked(Context c, String permission) {
        return c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(permission, false);
    }

    /** Notes that Android's question for these was shown (also from Rust's older ask by name, Plenty Core 0.35.0). */
    public static void markAsked(Context c, String[] permissions) {
        SharedPreferences.Editor e = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit();
        for (String p : permissions) if (p != null) e.putBoolean(p, true);
        e.apply();
    }

    /**
     * Opens Android's page {@code action} for this app, told as {@code data} (0 not at all, 1 as "package:", 2 as the
     * extra android.provider.extra.APP_PACKAGE), else {@code fallback} the same way, else App info. Not watched: for a
     * permission already allowed, or refused for good, tapped on the Permissions page (Plenty Core 0.35.0). False when
     * none of them would open.
     */
    public static boolean openPage(Activity a, String action, int data, String fallback, int fallbackData) {
        if (start(a, action, data)) return true;
        if (fallback != null && !fallback.isEmpty() && start(a, fallback, fallbackData)) return true;
        return start(a, android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, 1);
    }

    private static boolean start(Activity a, String action, int data) {
        try {
            if (action == null || action.isEmpty()) return false;
            Intent i = new Intent(action);
            if (data == 1) i.setData(android.net.Uri.fromParts("package", a.getPackageName(), null));
            if (data == 2) i.putExtra("android.provider.extra.APP_PACKAGE", a.getPackageName());
            // no resolveActivity: package visibility can hide Settings' pages from it; a missing page throws instead
            a.startActivity(i);
            return true;
        } catch (Throwable t) {
            Log.w(TAG, "a page couldn't be opened: " + t.getClass().getSimpleName());
            return false;
        }
    }

    /** Whether Android would show its question again with its "why" (after one "Don't allow"). */
    public static boolean rationale(Activity a, String permission) {
        try {
            return a.shouldShowRequestPermissionRationale(permission);
        } catch (Throwable t) {
            return false;
        }
    }

    // ------------------------------------------------------------------ the watch

    /** Something to run once the permission is allowed (the pick answers, closes the page it opened). */
    interface Allowed {
        void allowed();
    }

    private static final Handler main = new Handler(Looper.getMainLooper());
    private static String watching;
    private static Allowed onAllowed;
    private static String backWords, channelName;
    private static long until;
    private static Application app;
    /** How many of the app's screens are in front now (the pick's see-through one not counted). */
    private static int inFront;
    private static final Runnable tick = PlentyPermissionWatch::tick;

    private static final Application.ActivityLifecycleCallbacks life = new Application.ActivityLifecycleCallbacks() {
        @Override public void onActivityCreated(Activity a, Bundle b) {}
        @Override public void onActivityStarted(Activity a) {}
        @Override public void onActivityResumed(Activity a) {
            if (a instanceof PlentyPick) return;
            inFront++;
            // the app is back: the notification has nothing left to say
            NotificationManager nm = a.getSystemService(NotificationManager.class);
            if (nm != null) nm.cancel(NOTE);
        }
        @Override public void onActivityPaused(Activity a) {
            if (!(a instanceof PlentyPick) && inFront > 0) inFront--;
        }
        @Override public void onActivityStopped(Activity a) {}
        @Override public void onActivitySaveInstanceState(Activity a, Bundle b) {}
        @Override public void onActivityDestroyed(Activity a) {}
    };

    /**
     * Starts watching {@code key} for the screen {@code a} (the pick): {@code then} runs once it's allowed, on
     * Android's main thread. {@code back} is the notification's words ("Allowed. Back to Gallery"), {@code channel}
     * its channel's name ("Permissions"). One watch at a time: a new one replaces the last.
     */
    static void watch(Activity a, String key, String back, String channel, Allowed then) {
        stop();
        watching = key;
        onAllowed = then;
        backWords = back;
        channelName = channel;
        until = SystemClock.uptimeMillis() + FOR_MS;
        if (app == null) {
            app = a.getApplication();
            app.registerActivityLifecycleCallbacks(life);
        }
        inFront = 0;
        main.postDelayed(tick, EVERY_MS);
    }

    /** Stops watching (the person came back, or the pick answered). */
    static void stop() {
        main.removeCallbacks(tick);
        watching = null;
        onAllowed = null;
    }

    private static void tick() {
        String key = watching;
        if (key == null || app == null) return;
        if (granted(app, key)) {
            Allowed then = onAllowed;
            String words = backWords, name = channelName;
            stop();
            if (then != null) then.allowed();
            comeBack(app, words, name);
            return;
        }
        if (SystemClock.uptimeMillis() < until) main.postDelayed(tick, EVERY_MS);
        else stop();
    }

    /**
     * Brings the app forward: first the page closes (the pick's own doing), then, if the app still isn't in front
     * after a moment, its screen is started again in its task, and if Android didn't allow that either, the
     * notification.
     */
    private static void comeBack(Context c, String words, String channel) {
        main.postDelayed(() -> {
            if (inFront > 0) return;
            try {
                Intent i = home(c);
                if (i != null) c.startActivity(i);
            } catch (Throwable t) {
                Log.w(TAG, "the app couldn't come forward: " + t.getClass().getSimpleName());
            }
            main.postDelayed(() -> {
                if (inFront == 0) tellBack(c, words, channel);
            }, 900);
        }, 500);
    }

    /** The app's own screen, brought to the front where it is (never a second copy). */
    private static Intent home(Context c) {
        Intent launch = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
        if (launch == null || launch.getComponent() == null) return null;
        ComponentName screen = launch.getComponent();
        return new Intent().setComponent(screen)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
            .putExtra("plenty_permission_back", true);
    }

    /** The quiet notification, when notifications are allowed: tapping it opens the app where it was. */
    private static void tellBack(Context c, String words, String channel) {
        try {
            if (words == null || words.isEmpty()) return;
            NotificationManager nm = c.getSystemService(NotificationManager.class);
            if (nm == null || !nm.areNotificationsEnabled()) return;
            if (nm.getNotificationChannel(CHANNEL) == null) {
                NotificationChannel ch = new NotificationChannel(CHANNEL,
                    channel == null || channel.isEmpty() ? "Permissions" : channel, NotificationManager.IMPORTANCE_HIGH);
                ch.setSound(null, null);
                ch.enableVibration(false);
                nm.createNotificationChannel(ch);
            }
            Intent open = home(c);
            Notification.Builder b = new Notification.Builder(c, CHANNEL)
                .setSmallIcon(PlentyRing.icon(c))
                .setContentTitle(words)
                .setAutoCancel(true)
                .setOnlyAlertOnce(true)
                .setTimeoutAfter(60_000);
            if (open != null) {
                b.setContentIntent(PendingIntent.getActivity(c, NOTE, open,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
            }
            nm.notify(NOTE, b.build());
        } catch (Throwable t) {
            Log.w(TAG, "the notification couldn't be shown: " + t.getClass().getSimpleName());
        }
    }
}
