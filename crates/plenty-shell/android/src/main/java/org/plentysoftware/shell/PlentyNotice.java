package org.plentysoftware.shell;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.util.Log;

/**
 * A button on one of the app's notifications was tapped: Android tells this, and this hands the button's id and the
 * notification's number straight to the app's Rust. No logic here (docs/SHELL.md).
 */
public final class PlentyNotice extends BroadcastReceiver {
    private static native void action(Context context, String action, int note);

    @Override
    public void onReceive(Context context, Intent intent) {
        try {
            PlentyRust.load(context);
            action(context, intent.getStringExtra("action"), intent.getIntExtra("note", 0));
        } catch (Throwable t) {
            Log.w("PlentyNotice", "the button couldn't reach Rust", t);
        }
    }
}
