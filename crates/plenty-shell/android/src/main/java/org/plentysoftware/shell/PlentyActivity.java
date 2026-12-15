package org.plentysoftware.shell;

import android.app.NativeActivity;
import android.content.Intent;
import android.view.KeyEvent;

/**
 * The app's own screen (Android's NativeActivity, where Rust draws), with one addition: while the shell's ring service
 * is ringing, the volume keys go to the app's Rust (as on the plain ringing screen, PlentyRingScreen), so the app's own
 * ringing screen does what its Volume buttons setting says. A screen that asks for them (Plenty Recipes' Cooking,
 * plenty_shell::screen::volume_keys) gets each press queued for its Rust while nothing rings; at any other time
 * they're Android's. And a new intent
 * handed to the open screen (a page or files shared to an app that's already open: the screen is single-task) is kept
 * as the screen's intent, which plain NativeActivity drops, and noted for Rust (widget::took_new_intent). No logic
 * here (docs/SHELL.md "PlentyActivity").
 */
public class PlentyActivity extends NativeActivity {
    /** A new intent came since Rust last asked. */
    private static volatile boolean fresh;

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        fresh = true;
    }

    /** Whether a new intent came since the last ask; asking forgets it. */
    public static boolean takeFresh() {
        boolean was = fresh;
        fresh = false;
        return was;
    }

    /** A volume key pressed while ringing: its letting go is the app's too (the ring may have stopped by then). */
    private boolean taken;

    /** A screen asked for the volume keys. */
    private static volatile boolean screenKeys;
    /** The presses it hasn't read yet: 1 up, 0 down. */
    private static final java.util.concurrent.ConcurrentLinkedQueue<Integer> keys = new java.util.concurrent.ConcurrentLinkedQueue<>();

    /** Hands the volume keys to the screen, or gives them back to Android (presses not read are dropped). */
    public static void volumeKeys(boolean on) {
        screenKeys = on;
        keys.clear();
    }

    /** The next press (1 up, 0 down), or -1 for none. */
    public static int takeVolumeKey() {
        Integer k = keys.poll();
        return k == null ? -1 : k;
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        int code = event.getKeyCode();
        if (code == KeyEvent.KEYCODE_VOLUME_UP || code == KeyEvent.KEYCODE_VOLUME_DOWN) {
            boolean down = event.getAction() == KeyEvent.ACTION_DOWN;
            String id = PlentyRing.ringingId();
            if (down && id != null) {
                taken = true;
                if (event.getRepeatCount() == 0) {
                    PlentyAlarm.tell(this, "volume", id, code == KeyEvent.KEYCODE_VOLUME_UP ? 1 : 0);
                }
                return true;
            }
            if (!down && taken) {
                taken = false;
                return true;
            }
            if (screenKeys && id == null) {
                if (down && event.getRepeatCount() == 0 && keys.size() < 32) {
                    keys.add(code == KeyEvent.KEYCODE_VOLUME_UP ? 1 : 0);
                }
                return true;
            }
        }
        return super.dispatchKeyEvent(event);
    }
}
