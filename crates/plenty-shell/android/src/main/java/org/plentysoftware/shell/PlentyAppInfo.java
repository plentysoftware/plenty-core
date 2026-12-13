package org.plentysoftware.shell;

import android.content.Context;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;

import java.io.ByteArrayOutputStream;

/** Another installed app's name and icon, for Rust (plenty_shell::family::app_label and app_icon). Never throws. */
public final class PlentyAppInfo {
    private PlentyAppInfo() {}

    /** The app's name on the phone, or null if it isn't installed (or isn't visible to this app). */
    public static String label(Context c, String pkg) {
        try {
            PackageManager pm = c.getPackageManager();
            return pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString();
        } catch (Throwable t) {
            return null;
        }
    }

    /** The app's icon drawn at size × size as a PNG, or null. */
    public static byte[] icon(Context c, String pkg, int size) {
        try {
            Drawable d = c.getPackageManager().getApplicationIcon(pkg);
            Bitmap b = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
            Canvas canvas = new Canvas(b);
            d.setBounds(0, 0, size, size);
            d.draw(canvas);
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            b.compress(Bitmap.CompressFormat.PNG, 100, out);
            return out.toByteArray();
        } catch (Throwable t) {
            return null;
        }
    }
}
