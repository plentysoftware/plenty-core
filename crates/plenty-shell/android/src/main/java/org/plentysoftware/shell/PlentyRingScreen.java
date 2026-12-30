package org.plentysoftware.shell;

import android.app.Activity;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.text.format.DateFormat;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

import java.util.Date;

/**
 * The plain ringing screen (docs/SHELL.md "Alarms and ringing"): over the lock screen, turning the screen on, in the
 * ring's colours, with its title, the time, its line, and big Snooze (when it has one) and Stop buttons. It draws
 * from the ring alone, so it works before the first unlock and with the app's Rust not started: Clock's plainer
 * ringing screen (handover 5.3). Volume keys go to the app's Rust (the volume isn't changed); Back doesn't stop it.
 * Not final, for an app's stub.
 */
public class PlentyRingScreen extends Activity {
    private static volatile PlentyRingScreen showing;

    /** Closes the ringing screen, if it's showing. */
    static void closeAll() {
        final PlentyRingScreen s = showing;
        if (s != null) s.runOnUiThread(s::finish);
    }

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(true);
            setTurnScreenOn(true);
        } else {
            overLockOld();
        }
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if (Build.VERSION.SDK_INT >= 33) {
            // Back never stops a ring (with Android's predictive Back, onBackPressed isn't called)
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, () -> { });
        }
        JSONObject r = PlentyRing.current();
        if (r == null) {
            finish();
            return;
        }
        showing = this;
        draw(r);
    }

    @SuppressWarnings("deprecation")
    private void overLockOld() {
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED
            | WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON);
    }

    private int dp(float v) {
        return Math.round(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, getResources().getDisplayMetrics()));
    }

    /** Black or white, whichever reads on `bg`. */
    private static int on(int bg) {
        double l = 0.2126 * Color.red(bg) + 0.7152 * Color.green(bg) + 0.0722 * Color.blue(bg);
        return l > 150 ? Color.BLACK : Color.WHITE;
    }

    private void draw(JSONObject r) {
        int bg = 0xFF000000 | r.optInt("background", 0x37474F);
        int accent = 0xFF000000 | r.optInt("accent", 0xFFC107);
        int fg = on(bg);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setGravity(Gravity.CENTER_HORIZONTAL);
        root.setBackgroundColor(bg);
        root.setFitsSystemWindows(true);
        root.setPadding(dp(24), dp(48), dp(24), dp(32));

        // a lost phone being rung (plenty_shell::alarm::RingLook::Found, Plenty Core 0.35.2, K10): no time, the finder's
        // line big, and only Stop ringing, which works without unlocking
        boolean found = "found".equals(r.optString("look"));
        String line = r.optString("text");
        if (found) {
            View top = new View(this);
            root.addView(top, new LinearLayout.LayoutParams(1, 0, 1f));
            root.addView(text(r.optString("title"), 22, fg, false));
            if (!line.isEmpty()) root.addView(text(line, 32, fg, true));
        } else {
            root.addView(text(r.optString("title"), 28, fg, true));
            TextView time = text(DateFormat.getTimeFormat(this).format(new Date()), 72, fg, true);
            root.addView(time);
            if (!line.isEmpty()) root.addView(text(line, 22, fg, false));
        }

        View space = new View(this);
        root.addView(space, new LinearLayout.LayoutParams(1, 0, 1f));

        String snooze = found ? "" : r.optString("snooze");
        if (!snooze.isEmpty()) {
            root.addView(button(snooze, Color.TRANSPARENT, fg, fg, v -> {
                PlentyRing.answer(this, "snooze");
                finish();
            }));
            View gap = new View(this);
            root.addView(gap, new LinearLayout.LayoutParams(1, dp(16)));
        }
        String stop = r.optString("stop");
        root.addView(button(stop.isEmpty() ? "Stop" : stop, accent, on(accent), accent, v -> {
            PlentyRing.answer(this, "stop");
            finish();
        }));
        setContentView(root);
    }

    private TextView text(String words, int sp, int colour, boolean bold) {
        TextView t = new TextView(this);
        t.setText(words);
        t.setTextColor(colour);
        t.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        t.setGravity(Gravity.CENTER);
        if (bold) t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setPadding(0, dp(8), 0, dp(8));
        return t;
    }

    private Button button(String words, int fill, int colour, int edge, View.OnClickListener tap) {
        Button b = new Button(this);
        b.setText(words);
        b.setAllCaps(false);
        b.setTextColor(colour);
        b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 24);
        b.setMinHeight(dp(72));
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(fill);
        shape.setStroke(dp(2), edge);
        shape.setCornerRadius(dp(36));
        b.setBackground(shape);
        b.setOnClickListener(tap);
        b.setLayoutParams(new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(80)));
        return b;
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (PlentyRing.ringingId() == null) finish();
        // a ring handed to another app (Plenty Music's wake-up music): asked from here, which Android always allows
        else PlentyRing.handOverNow(this);
    }

    @Override
    public boolean onKeyDown(int keyCode, KeyEvent event) {
        if (keyCode == KeyEvent.KEYCODE_VOLUME_UP || keyCode == KeyEvent.KEYCODE_VOLUME_DOWN) {
            if (event.getRepeatCount() == 0) {
                PlentyAlarm.tell(this, "volume", PlentyRing.ringingId(), keyCode == KeyEvent.KEYCODE_VOLUME_UP ? 1 : 0);
            }
            return true;
        }
        return super.onKeyDown(keyCode, event);
    }

    @Override
    public boolean onKeyUp(int keyCode, KeyEvent event) {
        if (keyCode == KeyEvent.KEYCODE_VOLUME_UP || keyCode == KeyEvent.KEYCODE_VOLUME_DOWN) return true;
        return super.onKeyUp(keyCode, event);
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        // Back never stops a ring: Stop does
    }

    @Override
    protected void onDestroy() {
        if (showing == this) showing = null;
        super.onDestroy();
    }
}
