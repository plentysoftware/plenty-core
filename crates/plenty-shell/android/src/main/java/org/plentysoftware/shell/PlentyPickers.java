package org.plentysoftware.shell;

import android.app.Activity;
import android.app.DatePickerDialog;
import android.app.TimePickerDialog;
import android.util.Log;

/**
 * Android's own date and time pickers, as today's Plenty apps use them: Rust asks for one over the app's screen, and
 * the answer (or nothing, when the person backs out) goes straight back to Rust. No logic here (docs/SHELL.md).
 */
public final class PlentyPickers {
    private PlentyPickers() {}

    private static final String TAG = "PlentyPickers";

    /**
     * The app's Rust library is loaded by NativeActivity outside the class loader's list, so the answer's native
     * method (found by name) isn't seen from here until the class loader loads it too, as every other class here
     * does (Plenty Core 0.34.6: the answer never reached Rust, UnsatisfiedLinkError, Talk on the Pixel 3a).
     */
    private static void loadRust(Activity a) {
        try {
            PlentyRust.load(a);
        } catch (Throwable e) {
            Log.w(TAG, "the Rust library didn't load", e);
        }
    }

    /** year, month (1 to 12) and day, or -1s when the person backed out. */
    private static native void datePicked(int request, int year, int month, int day);

    /** hour (0 to 23) and minute, or -1s when the person backed out. */
    private static native void timePicked(int request, int hour, int minute);

    public static void date(final Activity a, final int request, final int year, final int month, final int day) {
        loadRust(a);
        a.runOnUiThread(() -> {
            final boolean[] done = {false};
            DatePickerDialog d = new DatePickerDialog(a, (view, y, m, dd) -> {
                done[0] = true;
                answerDate(request, y, m + 1, dd);
            }, year, month - 1, day);
            d.setOnDismissListener(x -> {
                if (!done[0]) answerDate(request, -1, -1, -1);
            });
            if (!showIn(a, d)) answerDate(request, -1, -1, -1);
        });
    }

    public static void time(final Activity a, final int request, final int hour, final int minute, final boolean h24) {
        loadRust(a);
        a.runOnUiThread(() -> {
            final boolean[] done = {false};
            TimePickerDialog d = new TimePickerDialog(a, (view, h, m) -> {
                done[0] = true;
                answerTime(request, h, m);
            }, hour, minute, h24);
            d.setOnDismissListener(x -> {
                if (!done[0]) answerTime(request, -1, -1);
            });
            if (!showIn(a, d)) answerTime(request, -1, -1);
        });
    }

    /** Shows the picker over the screen; false when that screen is closing (nothing picked, never a crash). */
    private static boolean showIn(Activity a, android.app.Dialog d) {
        if (a.isFinishing() || a.isDestroyed()) return false;
        try {
            d.show();
            return true;
        } catch (RuntimeException e) {
            Log.w("PlentyPickers", "the screen was closing", e);
            return false;
        }
    }

    private static void answerDate(int request, int y, int m, int d) {
        try {
            datePicked(request, y, m, d);
        } catch (Throwable t) {
            Log.w("PlentyPickers", "the date couldn't reach Rust", t);
        }
    }

    private static void answerTime(int request, int h, int m) {
        try {
            timePicked(request, h, m);
        } catch (Throwable t) {
            Log.w("PlentyPickers", "the time couldn't reach Rust", t);
        }
    }
}
