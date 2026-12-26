package org.plentysoftware.shell;

import android.app.Activity;
import android.app.Application;
import android.content.Context;
import android.os.Bundle;

/**
 * When the whole app goes to the background and comes back (Plenty Core 0.34.8, App lock's Lock again after): every
 * screen of the app counted as Android starts and stops it, whatever activity the app's manifest names (the plain
 * NativeActivity included), so a picker or the scanner opened over the app isn't "away". Registered once by Rust as
 * the app starts (plenty_shell::phone::Phone::kept). From Plenty Core 0.34.9 a comeback is told to Rust on Android's
 * Start (cameBack, plenty_ui::lock::came_back_now), before the screen is drawn again, so App lock is up before
 * anything under it shows; Rust can also read the counts (plenty_shell::screen::away). No other logic here.
 */
public final class PlentyAway {
    private PlentyAway() {}

    /** Screens of the app started now; the one open when Rust registers counts as one. */
    private static int started = 1;
    /** When the app last went to the background (ms since 1970), or 0. */
    private static volatile long stoppedAt;
    /** How many times it has come back from the background. */
    private static volatile long comebacks;
    private static boolean registered;
    /** Whether the app's Rust library answers cameBack. */
    private static boolean rust;

    /** Tells Rust the app came back from the background, which it left at {@code left} (ms since 1970). */
    private static native void cameBack(long left);

    /** Starts counting (once per process; later calls do nothing). */
    public static synchronized void register(Context c) {
        if (registered) return;
        Context app = c.getApplicationContext();
        if (!(app instanceof Application)) return;
        registered = true;
        try {
            PlentyRust.load(c);
            rust = true;
        } catch (Throwable t) {
            rust = false;
        }
        ((Application) app).registerActivityLifecycleCallbacks(new Application.ActivityLifecycleCallbacks() {
            @Override
            public void onActivityStarted(Activity a) {
                long left = 0;
                synchronized (PlentyAway.class) {
                    started++;
                    if (started == 1 && stoppedAt > 0) {
                        comebacks++;
                        left = stoppedAt;
                    }
                }
                if (left > 0 && rust) {
                    try {
                        cameBack(left);
                    } catch (Throwable t) {
                        rust = false;
                    }
                }
            }

            @Override
            public void onActivityStopped(Activity a) {
                synchronized (PlentyAway.class) {
                    started = Math.max(0, started - 1);
                    if (started == 0) stoppedAt = System.currentTimeMillis();
                }
            }

            @Override public void onActivityCreated(Activity a, Bundle b) {}
            @Override public void onActivityResumed(Activity a) {}
            @Override public void onActivityPaused(Activity a) {}
            @Override public void onActivitySaveInstanceState(Activity a, Bundle b) {}
            @Override public void onActivityDestroyed(Activity a) {}
        });
    }

    /** When the app last went to the background, or 0. */
    public static long stoppedAt() {
        return stoppedAt;
    }

    /** How many times the app has come back from the background since counting started. */
    public static long comebacks() {
        return comebacks;
    }
}
