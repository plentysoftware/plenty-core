package org.plentysoftware.shell;

import android.app.NativeActivity;
import android.content.Context;
import android.content.res.Configuration;
import android.content.Intent;
import android.os.Bundle;
import android.view.KeyEvent;

/**
 * The app's own screen (Android's NativeActivity, where Rust draws), with one addition: while the shell's ring service
 * is ringing, the volume keys go to the app's Rust (as on the plain ringing screen, PlentyRingScreen), so the app's own
 * ringing screen does what its Volume buttons setting says. A screen that asks for them (Plenty Recipes' Cooking,
 * plenty_shell::screen::volume_keys) gets each press queued for its Rust while nothing rings; at any other time
 * they're Android's. And a new intent
 * handed to the open screen (a page or files shared to an app that's already open: the screen is single-task) is kept
 * as the screen's intent, which plain NativeActivity drops, and noted for Rust (widget::took_new_intent). Opened by
 * the call notice's Answer, it answers the ringing call (PlentyInCall.answerFrom). No logic here (docs/SHELL.md
 * "PlentyActivity").
 */
public class PlentyActivity extends NativeActivity {
    /** A new intent came since Rust last asked. */
    private static volatile boolean fresh;

    @Override
    protected void onCreate(Bundle saved) {
        // opened by the call notice's Answer (Plenty Core 0.34.5): the ringing call answered as the screen opens
        if (saved == null) PlentyInCall.answerFrom(getIntent());
        super.onCreate(saved);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        PlentyInCall.answerFrom(intent);
        setIntent(intent);
        fresh = true;
    }

    /** When the screen last went to the background (ms since 1970), or 0; and how many times it has come back. */
    private static volatile long stoppedAt;
    private static volatile long starts;

    @Override
    protected void onStop() {
        stoppedAt = System.currentTimeMillis();
        super.onStop();
    }

    @Override
    protected void onStart() {
        super.onStart();
        if (stoppedAt > 0) starts++;
    }

    /** When the screen last went to the background, or 0 (App lock's Lock again after: plenty_shell::screen::away). */
    public static long stoppedAt() {
        return stoppedAt;
    }

    /** How many times the screen has come back from the background since the process started. */
    public static long starts() {
        return starts;
    }

    /** When the phone's own dark mode last came on while the screen was open (ms since 1970), or 0. */
    private static volatile long darkSince;

    @Override
    public void onConfigurationChanged(Configuration c) {
        boolean was = (getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        super.onConfigurationChanged(c);
        boolean now = (c.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        if (now && !was) darkSince = System.currentTimeMillis();
        if (!now) darkSince = 0;
    }

    /** Whether the phone's own dark mode is on now (plenty_shell::screen::phone_dark). */
    public static boolean isDark(Context c) {
        return (c.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
    }

    /** When dark mode came on while the screen was open, or 0 (plenty_shell::screen::dark_since). */
    public static long darkSince() {
        return darkSince;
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
