package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.content.Context;
import android.content.Intent;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.graphics.drawable.Icon;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * Launcher shortcuts (plenty_shell::shortcut): the icon's menu and pinning one to the home screen, through Android's
 * own ShortcutManager. Rust hands each shortcut as JSON (id, labels, the place it opens, and its icon: the app's
 * drawable, or a round badge in a colour with a few letters, drawn as Wallet 0.20.4 drew a card's). No logic here.
 */
public final class PlentyShortcut {
    private PlentyShortcut() {}

    public static boolean canPin(Context c) {
        ShortcutManager sm = c.getSystemService(ShortcutManager.class);
        return sm != null && sm.isRequestPinShortcutSupported();
    }

    public static boolean pin(Context c, String json) {
        try {
            ShortcutManager sm = c.getSystemService(ShortcutManager.class);
            if (sm == null || !sm.isRequestPinShortcutSupported()) return false;
            ShortcutInfo info = build(c, new JSONObject(json), 0);
            return info != null && sm.requestPinShortcut(info, null);
        } catch (Exception e) {
            Log.w("PlentyShortcut", "a shortcut couldn't be pinned", e);
            return false;
        }
    }

    public static void set(Context c, String json) {
        try {
            ShortcutManager sm = c.getSystemService(ShortcutManager.class);
            if (sm == null) return;
            JSONArray all = new JSONArray(json);
            List<ShortcutInfo> list = new ArrayList<>();
            for (int i = 0; i < all.length() && list.size() < sm.getMaxShortcutCountPerActivity(); i++) {
                JSONObject o = all.optJSONObject(i);
                ShortcutInfo info = o == null ? null : build(c, o, list.size());
                if (info != null) list.add(info);
            }
            sm.setDynamicShortcuts(list);
            // pinned ones with these ids take the new label, icon and place too
            if (!list.isEmpty()) sm.updateShortcuts(list);
        } catch (Exception e) {
            Log.w("PlentyShortcut", "the shortcuts couldn't be set", e);
        }
    }

    // the name is one of the app's own resources, looked up at run time: the shell is a library and can't see the app's R
    @SuppressLint("DiscouragedApi")
    private static ShortcutInfo build(Context c, JSONObject o, int rank) {
        Intent open = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
        if (open == null) return null;
        open.setAction(Intent.ACTION_VIEW).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK)
            .putExtra("plenty_open", o.optString("open"));
        ShortcutInfo.Builder b = new ShortcutInfo.Builder(c, o.optString("id"))
            .setShortLabel(o.optString("label"))
            .setLongLabel(o.optString("long"))
            .setIntent(open)
            .setRank(rank);
        Icon icon = null;
        if (o.has("badge") && !o.isNull("badge")) {
            icon = Icon.createWithBitmap(badge(c, (int) o.optLong("badge"), (int) o.optLong("on"), o.optString("letters")));
        } else if (!o.optString("drawable").isEmpty()) {
            int id = c.getResources().getIdentifier(o.optString("drawable"), "drawable", c.getPackageName());
            if (id != 0) icon = Icon.createWithResource(c, id);
        }
        if (icon == null && c.getApplicationInfo().icon != 0) icon = Icon.createWithResource(c, c.getApplicationInfo().icon);
        if (icon != null) b.setIcon(icon);
        return b.build();
    }

    /** A round badge in the colour with the letters in the middle (Wallet 0.20.4's Shortcuts.iconBitmap). */
    private static Bitmap badge(Context c, int colour, int on, String letters) {
        int size = Math.min((int) (108 * c.getResources().getDisplayMetrics().density), 324);
        Bitmap b = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(b);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setColor(colour | 0xFF000000);
        canvas.drawCircle(size / 2f, size / 2f, size / 2f, p);
        p.setColor(on);
        p.setTextSize(size * 0.34f);
        p.setTypeface(Typeface.DEFAULT_BOLD);
        p.setTextAlign(Paint.Align.CENTER);
        canvas.drawText(letters, size / 2f, size / 2f - (p.descent() + p.ascent()) / 2, p);
        return b;
    }
}
