package org.plentysoftware.shell;

import android.app.Activity;
import android.os.Build;
import android.view.WindowManager;

/**
 * Hide from screenshots: Android lets only the screen's own thread set the window's FLAG_SECURE. And, on Android 14
 * and newer, whether someone tried a screenshot (Activity.ScreenCaptureCallback), so the app can ask once whether
 * to allow them (Plenty Core 0.11.0). No logic here: Rust asks {@link #takeTried()} and decides.
 */
public final class PlentyScreen {
    private PlentyScreen() {}

    private static volatile boolean tried;
    private static Activity watching;

    /** Starts noticing screenshots on this screen (Android 14 and newer; a no-op before). */
    public static void watch(final Activity a) {
        if (Build.VERSION.SDK_INT < 34 || watching == a) return;
        a.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    a.registerScreenCaptureCallback(a.getMainExecutor(), new Activity.ScreenCaptureCallback() {
                        @Override
                        public void onScreenCaptured() {
                            tried = true;
                        }
                    });
                    watching = a;
                } catch (RuntimeException e) {
                    // the permission is missing or the screen is going: nothing to notice
                }
            }
        });
    }

    /** Whether a screenshot was tried since the last ask, then forgets it. */
    public static boolean takeTried() {
        boolean t = tried;
        tried = false;
        return t;
    }

    /** Whether this Android can say when a screenshot is tried (Android 14 and newer). */
    public static boolean canNotice() {
        return Build.VERSION.SDK_INT >= 34;
    }

    private static volatile int screenOffs;
    private static boolean listeningOff;

    /** Starts counting the times the screen turns off (Plenty Notes closes open locked notes then). Once per process. */
    public static synchronized void listenOff(final Activity a) {
        if (listeningOff) return;
        listeningOff = true;
        a.getApplicationContext().registerReceiver(new android.content.BroadcastReceiver() {
            @Override
            public void onReceive(android.content.Context c, android.content.Intent i) {
                screenOffs++;
            }
        }, new android.content.IntentFilter(android.content.Intent.ACTION_SCREEN_OFF));
    }

    /** How many times the screen has turned off since {@link #listenOff} (only ever goes up). */
    public static int offCount() {
        return screenOffs;
    }

    /** What Rust last asked for (Hide from screenshots, or a screen held out of them). */
    private static volatile boolean asked;
    /** A sensitive screen is open while the screen is shared or recorded (PlentyShield). */
    private static volatile boolean shielded;

    public static void secure(final Activity a, final boolean on) {
        asked = on;
        apply(a);
    }

    /** PlentyShield's half: kept apart from Rust's own ask, so neither undoes the other. */
    static void shield(final Activity a, final boolean on) {
        shielded = on;
        apply(a);
    }

    private static void apply(final Activity a) {
        a.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (asked || shielded) a.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
                else a.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
            }
        });
    }

    /** Hides the status and navigation bars (a swipe shows them for a moment), or shows them again (screen::bars). */
    @SuppressWarnings("deprecation")
    public static void bars(final Activity a, final boolean hidden) {
        a.runOnUiThread(() -> {
            android.view.Window w = a.getWindow();
            if (Build.VERSION.SDK_INT >= 30) {
                android.view.WindowInsetsController c = w.getInsetsController();
                if (c == null) return;
                if (hidden) {
                    c.setSystemBarsBehavior(android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                    c.hide(android.view.WindowInsets.Type.systemBars());
                } else {
                    c.show(android.view.WindowInsets.Type.systemBars());
                }
            } else {
                int flags = android.view.View.SYSTEM_UI_FLAG_FULLSCREEN | android.view.View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | android.view.View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY;
                w.getDecorView().setSystemUiVisibility(hidden ? flags : 0);
            }
        });
    }

    /** Keeps the screen on while the app shows (plenty_shell::screen::keep_on). */
    public static void keepOn(final Activity a, final boolean on) {
        a.runOnUiThread(() -> {
            if (on) a.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            else a.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        });
    }

    /** The window's brightness, 0.01 to 1, or -1 to follow the phone (plenty_shell::screen::brightness). */
    public static void brightness(final Activity a, final float level) {
        a.runOnUiThread(() -> {
            WindowManager.LayoutParams p = a.getWindow().getAttributes();
            p.screenBrightness = level;
            a.getWindow().setAttributes(p);
        });
    }

    /** Over the lock screen, turning the screen on (plenty_shell::screen::over_lock). */
    @SuppressWarnings("deprecation")
    public static void overLock(final Activity a, final boolean on) {
        a.runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT >= 27) {
                a.setShowWhenLocked(on);
                a.setTurnScreenOn(on);
            } else {
                int f = WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED | WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON;
                if (on) a.getWindow().addFlags(f);
                else a.getWindow().clearFlags(f);
            }
        });
    }
}
