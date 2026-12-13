package org.plentysoftware.shell;

import android.app.Activity;
import android.view.WindowManager;

/** Hide from screenshots: Android lets only the screen's own thread set the window's FLAG_SECURE. No logic here. */
public final class PlentyScreen {
    private PlentyScreen() {}

    public static void secure(final Activity a, final boolean on) {
        a.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (on) a.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
                else a.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
            }
        });
    }
}
