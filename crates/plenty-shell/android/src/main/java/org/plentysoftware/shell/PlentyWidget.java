package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.graphics.Bitmap;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.util.Log;
import android.view.View;
import android.widget.RemoteViews;

import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * A home-screen widget (docs/SHELL.md "Widgets, the tile and shortcuts"). The app declares this receiver with its own
 * widget info and layout; each draw and each tap goes to the app's Rust (plenty_widget), which says what every view
 * shows and does. A widget with a scrolling list (Plenty Core 0.12.0, To Do's Today and list widgets) also gets its
 * rows from Rust; the shell's PlentyWidgetRows hands them to Android, and a tap on a row goes through the shell's tiny
 * PlentyWidgetTap. No logic here: this only draws Rust's answer.
 */
public class PlentyWidget extends AppWidgetProvider {
    static final String TAP = "org.plentysoftware.shell.WIDGET_TAP";
    static final char SEP = '\u001f';

    /** The rows each widget showed last (its row layout first), for PlentyWidgetRows. */
    static final Map<Integer, List<String[]>> ROWS = new ConcurrentHashMap<>();
    static final Map<Integer, String> ROW_LAYOUT = new ConcurrentHashMap<>();

    private static native String[] draw(Context context, int id, String tap);

    @Override
    public void onUpdate(Context context, AppWidgetManager manager, int[] ids) {
        for (int id : ids) show(context, manager, id, null);
    }

    @Override
    public void onDeleted(Context context, int[] ids) {
        for (int id : ids) {
            ROWS.remove(id);
            ROW_LAYOUT.remove(id);
        }
        super.onDeleted(context, ids);
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        if (TAP.equals(intent.getAction())) {
            int id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID);
            String key = intent.getStringExtra("key");
            // the receiver is exported (Android's widget host needs it): a tap counts only with this install's check,
            // which only the app's own widgets carry, so another app's broadcast never presses a widget's button
            if (!fromOurWidget(context, intent)) return;
            if (id != AppWidgetManager.INVALID_APPWIDGET_ID && key != null) {
                show(context, AppWidgetManager.getInstance(context), id, key);
            }
            return;
        }
        super.onReceive(context, intent);
    }

    /**
     * The check every tap from this app's own widgets carries (Plenty Core 0.35.3, the review of exported components):
     * random, made once for this install and kept in the app's own preferences; only the app's own PendingIntents
     * (immutable, so no other app can read them) hold it.
     */
    static String tapCheck(Context context) {
        SharedPreferences prefs = context.getSharedPreferences("plenty_widget", Context.MODE_PRIVATE);
        String check = prefs.getString("tap_check", null);
        if (check == null) {
            byte[] made = new byte[16];
            new SecureRandom().nextBytes(made);
            StringBuilder hex = new StringBuilder();
            for (byte b : made) {
                hex.append(Character.forDigit((b >> 4) & 0xf, 16)).append(Character.forDigit(b & 0xf, 16));
            }
            check = hex.toString();
            prefs.edit().putString("tap_check", check).apply();
        }
        return check;
    }

    /** Whether a tap came from one of this app's own widgets (it carries this install's check). */
    static boolean fromOurWidget(Context context, Intent intent) {
        String check = intent.getStringExtra("check");
        return check != null && MessageDigest.isEqual(check.getBytes(StandardCharsets.UTF_8),
            tapCheck(context).getBytes(StandardCharsets.UTF_8));
    }

    /** Redraws every one of this app's widgets of this kind. */
    public static void refresh(Context context, Class<?> provider) {
        AppWidgetManager m = AppWidgetManager.getInstance(context);
        for (int id : m.getAppWidgetIds(new ComponentName(context, provider))) show(context, m, id, null);
    }

    /** Redraws every widget of every kind the app declares (Rust's widget::refresh, after a change or a sync). */
    public static void refreshAll(Context context) {
        try {
            PackageInfo info = context.getPackageManager().getPackageInfo(context.getPackageName(),
                PackageManager.GET_RECEIVERS | PackageManager.MATCH_DISABLED_COMPONENTS);
            if (info.receivers == null) return;
            AppWidgetManager m = AppWidgetManager.getInstance(context);
            for (ActivityInfo r : info.receivers) {
                try {
                    Class<?> k = Class.forName(r.name, false, context.getClassLoader());
                    if (!PlentyWidget.class.isAssignableFrom(k)) continue;
                    for (int id : m.getAppWidgetIds(new ComponentName(context, r.name))) show(context, m, id, null);
                } catch (Throwable ignored) {
                    // not one of ours
                }
            }
        } catch (Throwable t) {
            Log.w("PlentyWidget", "the widgets couldn't be redrawn", t);
        }
    }

    /** Asks Rust for the widget's view (after a tap on key, or null) and draws it. */
    // the name is one of the app's own resources, looked up at run time: the shell is a library and can't see the app's R
    @SuppressLint("DiscouragedApi")
    static void show(Context context, AppWidgetManager manager, int id, String tap) {
        String[] lines = ask(context, id, tap);
        if (lines == null || lines.length == 0) return;
        String pkg = context.getPackageName();
        int layout = context.getResources().getIdentifier(lines[0], "layout", pkg);
        if (layout == 0) return;
        RemoteViews v = new RemoteViews(pkg, layout);
        int list = 0;
        String rowLayout = null;
        List<String[]> rows = new ArrayList<>();
        for (int i = 1; i < lines.length; i++) {
            String[] p = split(lines[i]);
            if (p == null) continue;
            if (rowLayout != null) {
                // everything after "rows" belongs to the rows; "row" starts each one
                rows.add(p);
                continue;
            }
            if ("rows".equals(p[0])) {
                list = context.getResources().getIdentifier(p[1], "id", pkg);
                rowLayout = p[2];
                continue;
            }
            apply(context, v, p, id, manager, false);
        }
        if (list != 0 && rowLayout != null) {
            ROWS.put(id, rows);
            ROW_LAYOUT.put(id, rowLayout);
            Intent svc = new Intent().setComponent(PlentyParts.find(context, PlentyWidgetRows.class, PlentyParts.SERVICE))
                .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
                .setData(Uri.parse("plenty-rows://" + id));
            v.setRemoteAdapter(list, svc);
            Intent template = new Intent().setComponent(PlentyParts.find(context, PlentyWidgetTap.class, PlentyParts.ACTIVITY))
                .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
                .setData(Uri.parse("plenty-widget-row://" + id));
            int mutable = Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0;
            v.setPendingIntentTemplate(list, PendingIntent.getActivity(context, id, template,
                PendingIntent.FLAG_UPDATE_CURRENT | mutable));
        }
        manager.updateAppWidget(id, v);
        if (list != 0) manager.notifyAppWidgetViewDataChanged(id, list);
    }

    /** Whether the home screen can be asked to place a widget. */
    public static boolean canPin(Context context) {
        try {
            return AppWidgetManager.getInstance(context).isRequestPinAppWidgetSupported();
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** Asks the home screen to place a widget of the kind `receiver` (a class name); false when it can't be asked. */
    public static boolean pin(Context context, String receiver) {
        if (!canPin(context)) return false;
        try {
            return AppWidgetManager.getInstance(context)
                .requestPinAppWidget(new ComponentName(context.getPackageName(), receiver), null, null);
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** The app's answer, or null. */
    static String[] ask(Context context, int id, String tap) {
        try {
            PlentyRust.load(context);
            return draw(context, id, tap);
        } catch (Throwable t) {
            Log.w("PlentyWidget", "the widget couldn't be drawn", t);
            return null;
        }
    }

    /** One instruction on the widget, or (inRow) on one row of its list. */
    // the name is one of the app's own resources, looked up at run time: the shell is a library and can't see the app's R
    @SuppressLint("DiscouragedApi")
    static void apply(Context context, RemoteViews v, String[] p, int id, AppWidgetManager manager, boolean inRow) {
        String pkg = context.getPackageName();
        int view = context.getResources().getIdentifier(p[1], "id", pkg);
        if (view == 0) return;
        try {
            switch (p[0]) {
                case "text": v.setTextViewText(view, p[2]); break;
                case "spoken": v.setContentDescription(view, p[2]); break;
                case "zone": v.setString(view, "setTimeZone", p[2]); break;
                case "colour": v.setTextColor(view, (int) Long.parseLong(p[2])); break;
                case "back": v.setInt(view, "setBackgroundColor", (int) Long.parseLong(p[2])); break;
                case "round": {
                    int c = (int) Long.parseLong(p[2]);
                    if (Build.VERSION.SDK_INT >= 31) {
                        v.setColorStateList(view, "setBackgroundTintList", android.content.res.ColorStateList.valueOf(c));
                    } else {
                        v.setInt(view, "setBackgroundColor", c);
                    }
                    break;
                }
                case "backres": {
                    int res = context.getResources().getIdentifier(p[2], "drawable", pkg);
                    if (res != 0) v.setInt(view, "setBackgroundResource", res);
                    break;
                }
                case "tint": v.setInt(view, "setColorFilter", (int) Long.parseLong(p[2])); break;
                case "image": {
                    int res = context.getResources().getIdentifier(p[2], "drawable", pkg);
                    if (res != 0) v.setImageViewResource(view, res);
                    break;
                }
                // a photo file, made small (Plenty Gallery's folder widget)
                case "photo": {
                    Bitmap b = PlentyMedia.small(p[2], 480);
                    if (b != null) v.setImageViewBitmap(view, b);
                    break;
                }
                // a ProgressBar's fill, 0 to 1000 (Budget's S2 bar under Left to spend)
                case "progress": v.setProgressBar(view, 1000, Math.max(0, Math.min(1000, Integer.parseInt(p[2]))), false); break;
                // a Chronometer counting up from a time (ms since 1970), or standing still (Voice Recorder's widgets)
                case "chrono": {
                    String[] c = p[2].split(",");
                    long since = Long.parseLong(c[0]);
                    long base = android.os.SystemClock.elapsedRealtime() - (System.currentTimeMillis() - since);
                    v.setChronometer(view, base, null, c.length > 1 && "1".equals(c[1]));
                    break;
                }
                case "shown": v.setViewVisibility(view, "1".equals(p[2]) ? View.VISIBLE : View.GONE); break;
                case "strike": {
                    int flags = android.graphics.Paint.ANTI_ALIAS_FLAG
                        | ("1".equals(p[2]) ? android.graphics.Paint.STRIKE_THRU_TEXT_FLAG : 0);
                    v.setInt(view, "setPaintFlags", flags);
                    break;
                }
                case "empty": {
                    int empty = context.getResources().getIdentifier(p[2], "id", pkg);
                    if (empty != 0) v.setEmptyView(view, empty);
                    break;
                }
                case "tap": {
                    if (inRow) {
                        v.setOnClickFillInIntent(view, new Intent().putExtra("key", p[2])
                            .putExtra("provider", receiverFor(manager, id)));
                        break;
                    }
                    Intent t = new Intent(context, PlentyWidget.class).setAction(TAP)
                        .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id).putExtra("key", p[2])
                        .putExtra("check", tapCheck(context))
                        .setData(Uri.parse("plenty-widget://" + id + "/" + p[1]));
                    t.setComponent(new ComponentName(context, receiverFor(manager, id)));
                    v.setOnClickPendingIntent(view, PendingIntent.getBroadcast(context, 0, t,
                        PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE));
                    break;
                }
                case "open": {
                    if (inRow) {
                        v.setOnClickFillInIntent(view, new Intent().putExtra("open", p[2]));
                        break;
                    }
                    Intent o = context.getPackageManager().getLaunchIntentForPackage(pkg);
                    if (o == null) break;
                    o.putExtra("plenty_open", p[2]).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK)
                        .setData(Uri.parse("plenty-open://" + id + "/" + p[1]));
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

    /** The app's own receiver class for this widget (it may extend this one), so taps come back to it. */
    static String receiverFor(AppWidgetManager manager, int id) {
        android.appwidget.AppWidgetProviderInfo info = manager.getAppWidgetInfo(id);
        return info != null ? info.provider.getClassName() : PlentyWidget.class.getName();
    }

    static String[] split(String line) {
        int a = line.indexOf(SEP);
        int b = a < 0 ? -1 : line.indexOf(SEP, a + 1);
        if (a < 0 || b < 0) return null;
        return new String[] {line.substring(0, a), line.substring(a + 1, b), line.substring(b + 1)};
    }
}
