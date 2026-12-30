package org.plentysoftware.shell;

import java.lang.ref.WeakReference;

import androidx.annotation.ChecksSdkIntAtLeast;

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
    private static WeakReference<Activity> watching = new WeakReference<>(null);

    /** Starts noticing screenshots on this screen (Android 14 and newer; a no-op before). */
    public static void watch(final Activity a) {
        if (Build.VERSION.SDK_INT < 34 || watching.get() == a) return;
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
                    watching = new WeakReference<>(a);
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
    @ChecksSdkIntAtLeast(api = 34)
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

    /** Where the last Allow screenshot once got to: 0 not yet, 1 saved, -1 not taken (plenty_shell::files). */
    private static volatile int snapped;

    /**
     * Allow screenshot once (Plenty Core 0.34.8; Declan's feedback 2): lets this one picture of the screen through
     * Hide from screenshots and saves it with the phone's screenshots (Pictures/Screenshots; the app's own Pictures
     * folder before Android 10, which needs no permission), then blocks screenshots again. Nothing is taken while a
     * screen is held out of them (PlentyShield). The notice has closed by then: the picture waits a moment for it.
     */
    public static void snapOnce(final Activity a, final String name) {
        snapped = 0;
        a.runOnUiThread(() -> {
            if (shielded) {
                snapped = -1;
                return;
            }
            final android.view.Window w = a.getWindow();
            w.clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
            final android.os.Handler h = new android.os.Handler(android.os.Looper.getMainLooper());
            h.postDelayed(() -> {
                android.view.View v = w.getDecorView();
                if (v.getWidth() <= 0 || v.getHeight() <= 0) {
                    snapped = -1;
                    apply(a);
                    return;
                }
                final android.graphics.Bitmap b = android.graphics.Bitmap.createBitmap(v.getWidth(), v.getHeight(),
                        android.graphics.Bitmap.Config.ARGB_8888);
                try {
                    android.view.PixelCopy.request(w, b, result -> {
                        apply(a);
                        if (result == android.view.PixelCopy.SUCCESS) {
                            new Thread(() -> save(a, b, name)).start();
                        } else {
                            snapped = -1;
                            android.util.Log.w("PlentyScreen", "Allowed screenshot once: not taken (" + result + ")");
                        }
                    }, h);
                } catch (RuntimeException e) {
                    snapped = -1;
                    apply(a);
                }
            }, 450);
        });
    }

    /** Where the last {@link #snapOnce} got to: 0 not yet, 1 saved, -1 not taken. */
    public static int snapState() {
        return snapped;
    }

    private static void save(Activity a, android.graphics.Bitmap b, String name) {
        String file = (name == null || name.isEmpty() ? "Screenshot" : name) + "_" + System.currentTimeMillis() + ".png";
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                android.content.ContentResolver r = a.getContentResolver();
                android.content.ContentValues v = new android.content.ContentValues();
                v.put(android.provider.MediaStore.MediaColumns.DISPLAY_NAME, file);
                v.put(android.provider.MediaStore.MediaColumns.MIME_TYPE, "image/png");
                v.put(android.provider.MediaStore.MediaColumns.RELATIVE_PATH,
                        android.os.Environment.DIRECTORY_PICTURES + "/Screenshots");
                v.put(android.provider.MediaStore.MediaColumns.IS_PENDING, 1);
                android.net.Uri u = r.insert(android.provider.MediaStore.Images.Media.EXTERNAL_CONTENT_URI, v);
                if (u == null) throw new java.io.IOException("no room for it");
                try (java.io.OutputStream o = r.openOutputStream(u)) {
                    if (o == null || !b.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, o)) {
                        throw new java.io.IOException("not written");
                    }
                }
                v.clear();
                v.put(android.provider.MediaStore.MediaColumns.IS_PENDING, 0);
                r.update(u, v, null, null);
            } else {
                java.io.File dir = a.getExternalFilesDir(android.os.Environment.DIRECTORY_PICTURES);
                if (dir == null) throw new java.io.IOException("no pictures folder");
                try (java.io.OutputStream o = new java.io.FileOutputStream(new java.io.File(dir, file))) {
                    if (!b.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, o)) {
                        throw new java.io.IOException("not written");
                    }
                }
            }
            snapped = 1;
            android.util.Log.i("PlentyScreen", "Allowed screenshot once: saved " + file);
        } catch (java.io.IOException | RuntimeException e) {
            snapped = -1;
            android.util.Log.w("PlentyScreen", "Allowed screenshot once: not saved");
        } finally {
            b.recycle();
        }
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
