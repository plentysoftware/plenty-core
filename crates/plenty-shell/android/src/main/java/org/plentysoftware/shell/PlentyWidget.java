package org.plentysoftware.shell;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.util.Log;
import android.widget.RemoteViews;

/**
 * A home-screen widget (docs/SHELL.md "Widgets, the tile and shortcuts"). The app declares this receiver with its own
 * widget info and layout; each draw and each tap goes to the app's Rust (plenty_widget), which says what every view
 * shows and does. No logic here: this only draws Rust's answer.
 */
public class PlentyWidget extends AppWidgetProvider {
    static final String TAP = "org.plentysoftware.shell.WIDGET_TAP";
    private static final char SEP = '\u001f';

    private static native String[] draw(Context context, int id, String tap);

    @Override
    public void onUpdate(Context context, AppWidgetManager manager, int[] ids) {
        for (int id : ids) show(context, manager, id, null);
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        if (TAP.equals(intent.getAction())) {
            int id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID);
            String key = intent.getStringExtra("key");
            if (id != AppWidgetManager.INVALID_APPWIDGET_ID && key != null) {
                show(context, AppWidgetManager.getInstance(context), id, key);
            }
            return;
        }
        super.onReceive(context, intent);
    }

    /** Redraws every one of this app's widgets (the app calls it through Rust after a change). */
    public static void refresh(Context context, Class<?> provider) {
        AppWidgetManager m = AppWidgetManager.getInstance(context);
        for (int id : m.getAppWidgetIds(new ComponentName(context, provider))) show(context, m, id, null);
    }

    private static void show(Context context, AppWidgetManager manager, int id, String tap) {
        String[] lines;
        try {
            PlentyRust.load(context);
            lines = draw(context, id, tap);
        } catch (Throwable t) {
            Log.w("PlentyWidget", "the widget couldn't be drawn", t);
            return;
        }
        if (lines == null || lines.length == 0) return;
        String pkg = context.getPackageName();
        int layout = context.getResources().getIdentifier(lines[0], "layout", pkg);
        if (layout == 0) return;
        RemoteViews v = new RemoteViews(pkg, layout);
        for (int i = 1; i < lines.length; i++) {
            String[] p = split(lines[i]);
            if (p == null) continue;
            int view = context.getResources().getIdentifier(p[1], "id", pkg);
            if (view == 0) continue;
            try {
                switch (p[0]) {
                    case "text": v.setTextViewText(view, p[2]); break;
                    case "spoken": v.setContentDescription(view, p[2]); break;
                    case "zone": v.setString(view, "setTimeZone", p[2]); break;
                    case "shown": v.setViewVisibility(view, "1".equals(p[2]) ? android.view.View.VISIBLE : android.view.View.GONE); break;
                    case "colour": v.setTextColor(view, (int) Long.parseLong(p[2])); break;
                    case "back": v.setInt(view, "setBackgroundColor", (int) Long.parseLong(p[2])); break;
                    case "backres": {
                        int res = context.getResources().getIdentifier(p[2], "drawable", pkg);
                        if (res != 0) v.setInt(view, "setBackgroundResource", res);
                        break;
                    }
                    case "tap": {
                        Intent t = new Intent(context, PlentyWidget.class).setAction(TAP)
                            .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id).putExtra("key", p[2])
                            .setData(android.net.Uri.parse("plenty-widget://" + id + "/" + p[1]));
                        t.setComponent(new ComponentName(context, receiverFor(context, manager, id)));
                        v.setOnClickPendingIntent(view, PendingIntent.getBroadcast(context, 0, t,
                            PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE));
                        break;
                    }
                    case "open": {
                        Intent o = context.getPackageManager().getLaunchIntentForPackage(pkg);
                        if (o == null) break;
                        o.putExtra("plenty_open", p[2]).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK)
                            .setData(android.net.Uri.parse("plenty-open://" + id + "/" + p[1]));
                        v.setOnClickPendingIntent(view, PendingIntent.getActivity(context, 0, o,
                            PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE));
                        break;
                    }
                    default: break;
                }
            } catch (NumberFormatException e) {
                // a colour that isn't one: left as the layout has it
            }
        }
        manager.updateAppWidget(id, v);
    }

    /** The app's own receiver class for this widget (it may extend this one), so taps come back to it. */
    private static String receiverFor(Context context, AppWidgetManager manager, int id) {
        android.appwidget.AppWidgetProviderInfo info = manager.getAppWidgetInfo(id);
        return info != null ? info.provider.getClassName() : PlentyWidget.class.getName();
    }

    private static String[] split(String line) {
        int a = line.indexOf(SEP);
        int b = a < 0 ? -1 : line.indexOf(SEP, a + 1);
        if (a < 0 || b < 0) return null;
        return new String[] {line.substring(0, a), line.substring(a + 1, b), line.substring(b + 1)};
    }
}
