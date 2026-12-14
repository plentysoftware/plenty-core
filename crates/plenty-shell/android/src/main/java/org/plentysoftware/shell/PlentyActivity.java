package org.plentysoftware.shell;

import android.app.NativeActivity;
import android.view.KeyEvent;

/**
 * The app's own screen (Android's NativeActivity, where Rust draws), with one addition: while the shell's ring service
 * is ringing, the volume keys go to the app's Rust (as on the plain ringing screen, PlentyRingScreen), so the app's own
 * ringing screen does what its Volume buttons setting says. At any other time they're Android's. No logic here
 * (docs/SHELL.md "PlentyActivity").
 */
public class PlentyActivity extends NativeActivity {
    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        int code = event.getKeyCode();
        if (code == KeyEvent.KEYCODE_VOLUME_UP || code == KeyEvent.KEYCODE_VOLUME_DOWN) {
            String id = PlentyRing.ringingId();
            if (id != null) {
                if (event.getAction() == KeyEvent.ACTION_DOWN && event.getRepeatCount() == 0) {
                    PlentyAlarm.tell(this, "volume", id, code == KeyEvent.KEYCODE_VOLUME_UP ? 1 : 0);
                }
                return true;
            }
        }
        return super.dispatchKeyEvent(event);
    }
}
