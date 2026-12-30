package org.plentysoftware.shell;


import android.app.Activity;
import android.appwidget.AppWidgetManager;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;

/**
 * A tap on a row of a widget's list (docs/SHELL.md "Widgets with a list"). Android lets a list's rows share only one
 * kind of tap, so every row tap comes here: a tick goes to the app's Rust (and the widget is drawn again), the words
 * open the app at their place. It shows nothing and closes straight away. No logic here.
 */
public class PlentyWidgetTap extends Activity {
    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        Intent in = getIntent();
        int id = in.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID);
        String key = in.getStringExtra("key");
        String open = in.getStringExtra("open");
        if (id != AppWidgetManager.INVALID_APPWIDGET_ID && key != null) {
            // drawn off the main thread (Rust's answer and the widget's views), as the list's rows already are; this
            // screen closes straight away as before
            final Context app = getApplicationContext();
            final AppWidgetManager m = AppWidgetManager.getInstance(app);
            new Thread(new Draw(app, m, id, key), "plenty-widget-tap").start();
        } else if (open != null) {
            Intent o = getPackageManager().getLaunchIntentForPackage(getPackageName());
            if (o != null) {
                o.putExtra("plenty_open", open).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
                startActivity(o);
            }
        }
        finish();
        overridePendingTransition(0, 0);
    }

    /** Draws one widget after a tap, on its own thread. */
    private static final class Draw implements Runnable {
        private final Context app;
        private final AppWidgetManager m;
        private final int id;
        private final String key;

        Draw(Context app, AppWidgetManager m, int id, String key) {
            this.app = app;
            this.m = m;
            this.id = id;
            this.key = key;
        }

        @Override
        public void run() {
            PlentyWidget.show(app, m, id, key);
        }
    }
}
