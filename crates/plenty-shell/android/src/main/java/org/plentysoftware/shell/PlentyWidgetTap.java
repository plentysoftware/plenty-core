package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.app.Activity;
import android.appwidget.AppWidgetManager;
import android.content.Intent;
import android.os.Bundle;

/**
 * A tap on a row of a widget's list (docs/SHELL.md "Widgets with a list"). Android lets a list's rows share only one
 * kind of tap, so every row tap comes here: a tick goes to the app's Rust (and the widget is drawn again), the words
 * open the app at their place. It shows nothing and closes straight away. No logic here.
 */
public class PlentyWidgetTap extends Activity {
    @Override
    // PlentyWidget.show runs on the main thread from every caller, the widget provider too; moving it is a change of its own (Later improvements)
    @SuppressLint("ThreadConstraint")
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        Intent in = getIntent();
        int id = in.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID);
        String key = in.getStringExtra("key");
        String open = in.getStringExtra("open");
        if (id != AppWidgetManager.INVALID_APPWIDGET_ID && key != null) {
            PlentyWidget.show(getApplicationContext(), AppWidgetManager.getInstance(this), id, key);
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
}
