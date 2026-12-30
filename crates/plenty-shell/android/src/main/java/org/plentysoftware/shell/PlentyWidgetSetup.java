package org.plentysoftware.shell;

import android.app.Activity;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProviderInfo;
import android.content.Intent;
import android.os.Bundle;

/**
 * Setting up a widget as it's placed (docs/SHELL.md "Widgets with a list"): To Do's list widget asks which list. The
 * widget's info names this as its configure activity; it lets Android place the widget straight away and opens the
 * app at the place "widget_setup:<widget id>", where the app asks with its own plenty-ui screen, keeps the choice and
 * calls widget::refresh. Until then the app's widget view says what to do ("Tap to pick a list"). No logic here.
 */
public class PlentyWidgetSetup extends Activity {
    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        int id = getIntent().getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID);
        // exported, as Android's widget host needs: any app could start it, so only a widget placed for this app is
        // set up (Plenty Core 0.35.3, the review of exported components)
        AppWidgetProviderInfo info = id == AppWidgetManager.INVALID_APPWIDGET_ID
            ? null : AppWidgetManager.getInstance(this).getAppWidgetInfo(id);
        if (info == null || info.provider == null || !getPackageName().equals(info.provider.getPackageName())) {
            setResult(RESULT_CANCELED);
            finish();
            return;
        }
        setResult(RESULT_OK, new Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id));
        Intent o = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (o != null) {
            o.putExtra("plenty_open", "widget_setup:" + id).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
            startActivity(o);
        }
        finish();
    }
}
