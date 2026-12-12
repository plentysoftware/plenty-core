package org.plentysoftware.shell;

import android.app.Activity;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.util.Log;

/**
 * Join once, the older way (Plenty Connect 0.2; the Kotlin ConnectAutoJoinActivity): another Plenty app hands this
 * app a code to join with. Android says who's asking (it waits for an answer); Rust checks them and joins, off the
 * main thread; this hands the answer back in the Kotlin's words. No logic here (docs/SHELL.md).
 */
public final class PlentyJoinOnce extends Activity {
    /** {ok, problem, already} ("1" for yes), or null to refuse without a word. */
    private static native String[] join(Context context, String caller, String link, String device);

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        ComponentName from = getCallingActivity();
        final String caller = from == null ? null : from.getPackageName();
        if (caller == null) {
            done(null);
            return;
        }
        final String link = getIntent().getStringExtra("plenty_connect_link");
        final String device = getIntent().getStringExtra("plenty_connect_device_name");
        final Context app = getApplicationContext();
        new Thread(() -> {
            String[] answer = null;
            try {
                PlentyRust.load(app);
                answer = join(app, caller, link, device);
            } catch (Throwable t) {
                Log.w("PlentyJoinOnce", "the join couldn't reach Rust", t);
            }
            final String[] a = answer;
            runOnUiThread(() -> done(a));
        }, "plenty-join-once").start();
    }

    private void done(String[] a) {
        if (a == null || a.length < 3) {
            setResult(RESULT_CANCELED);
        } else {
            Intent i = new Intent().putExtra("plenty_connect_problem", a[1])
                .putExtra("plenty_connect_already", "1".equals(a[2]));
            setResult("1".equals(a[0]) ? RESULT_OK : RESULT_CANCELED, i);
        }
        finish();
    }
}
