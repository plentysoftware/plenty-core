package org.plentysoftware.shell;

import android.app.RemoteInput;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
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
            String a = intent.getStringExtra("action");
            // a Reply button (notify::show_with_reply): the words typed come after the button's id, on a new line
            Bundle typed = RemoteInput.getResultsFromIntent(intent);
            CharSequence words = typed == null ? null : typed.getCharSequence("plenty_reply");
            if (a != null && words != null) a = a + "\n" + words;
            action(context, a, intent.getIntExtra("note", 0));
        } catch (Throwable t) {
            Log.w("PlentyNotice", "the button couldn't reach Rust", t);
        }
    }
}
