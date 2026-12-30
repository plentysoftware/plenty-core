package org.plentysoftware.shell;

import java.lang.ref.WeakReference;

import androidx.annotation.ChecksSdkIntAtLeast;

import android.app.Activity;
import android.content.Context;
import android.os.Build;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;

/**
 * The privacy round's screen protections (docs/SHELL.md "Shield"), passed through for Rust:
 * <ul>
 * <li>Hide while the screen is shared or recorded (Android 15 and newer): while a screen Rust calls sensitive is open
 * and Android says the app's window is being recorded or cast, the window is kept out of it (FLAG_SECURE, through
 * PlentyScreen so Hide from screenshots and a held screen still count).</li>
 * <li>Tap protection (Android 12 and newer): other apps' overlays are hidden while an important step is on screen
 * (Window.setHideOverlayWindows), so nothing can lie over a button and pass the tap through.</li>
 * <li>The private keyboard: a system property Plenty's patched Slint text box reads
 * (vendor/slint-private-keyboard.patch), asking the keyboard not to learn what's typed.</li>
 * </ul>
 * No logic beyond "sensitive and recorded"; Rust decides what's sensitive.
 */
public final class PlentyShield {
    private PlentyShield() {}

    /** The property the patched text box reads. */
    public static final String KEYBOARD_PROPERTY = "org.plentysoftware.private-keyboard";

    private static volatile boolean sensitive;
    private static volatile boolean recording;
    private static WeakReference<Activity> watching = new WeakReference<>(null);

    /** Starts noticing recording and casting of this screen (Android 15 and newer; a no-op before). */
    public static void watch(final Activity a) {
        if (Build.VERSION.SDK_INT < 35 || watching.get() == a) return;
        a.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    int now = a.getWindowManager().addScreenRecordingCallback(a.getMainExecutor(),
                            new java.util.function.Consumer<Integer>() {
                                @Override
                                public void accept(Integer state) {
                                    recording = state != null && state == WindowManager.SCREEN_RECORDING_STATE_VISIBLE;
                                    PlentyScreen.shield(a, sensitive && recording);
                                }
                            });
                    recording = now == WindowManager.SCREEN_RECORDING_STATE_VISIBLE;
                    watching = new WeakReference<>(a);
                    PlentyScreen.shield(a, sensitive && recording);
                } catch (RuntimeException e) {
                    // the permission is missing or the screen is going: nothing to notice
                }
            }
        });
    }

    /** Whether Android says the app's screen is being recorded or shared now. */
    public static boolean recording() {
        return recording;
    }

    /** Whether this Android can say (Android 15 and newer). */
    @ChecksSdkIntAtLeast(api = 35)
    public static boolean canNotice() {
        return Build.VERSION.SDK_INT >= 35;
    }

    /** A sensitive screen opened (or closed). */
    public static void sensitive(Activity a, boolean on) {
        sensitive = on;
        watch(a);
        PlentyScreen.shield(a, sensitive && recording);
    }

    /** Hides other apps' overlays while an important step is on screen (Android 12 and newer), or stops. */
    public static void guardTaps(final Activity a, final boolean on) {
        if (Build.VERSION.SDK_INT < 31) return;
        a.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    a.getWindow().setHideOverlayWindows(on);
                } catch (RuntimeException e) {
                    // the permission is missing: nothing hidden
                }
            }
        });
    }

    /** Asks the keyboard not to learn what's typed (on), or lets it again, from the next text box it opens for. */
    public static void privateKeyboard(final Activity a, final boolean on) {
        System.setProperty(KEYBOARD_PROPERTY, on ? "1" : "0");
        a.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                View v = a.getCurrentFocus();
                InputMethodManager imm = (InputMethodManager) a.getSystemService(Context.INPUT_METHOD_SERVICE);
                if (v != null && imm != null) imm.restartInput(v);
            }
        });
    }
}
