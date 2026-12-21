package org.plentysoftware.shell;

import android.content.Context;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;

/**
 * Another installed app's name, icon and version code, for Rust (plenty_shell::family::app_label, app_icon and
 * app_version). Never throws.
 */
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

    /** The app's version code (the long one from Android 9), or -1 if it isn't installed (or isn't visible to this app). */
    @SuppressWarnings("deprecation")
    public static long version(Context c, String pkg) {
        try {
            android.content.pm.PackageInfo info = c.getPackageManager().getPackageInfo(pkg, 0);
            return android.os.Build.VERSION.SDK_INT >= 28 ? info.getLongVersionCode() : info.versionCode;
        } catch (Throwable t) {
            return -1;
        }
    }

    /** The app's icon drawn at size × size: its pixels as premultiplied RGBA bytes (Android's ARGB_8888 in memory), or null. */
    public static byte[] icon(Context c, String pkg, int size) {
        try {
            Drawable d = c.getPackageManager().getApplicationIcon(pkg);
            Bitmap b = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
            Canvas canvas = new Canvas(b);
            d.setBounds(0, 0, size, size);
            d.draw(canvas);
            java.nio.ByteBuffer out = java.nio.ByteBuffer.allocate(size * size * 4);
            b.copyPixelsToBuffer(out);
            return out.array();
        } catch (Throwable t) {
            return null;
        }
    }
}
