package org.plentysoftware.shell;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.pdf.PdfRenderer;
import android.net.Uri;
import android.os.ParcelFileDescriptor;

import java.io.File;

/**
 * PDF pages as pictures (plenty_shell::pdf): Android's own PdfRenderer, the Standard's allowed PDF reader. Opens the
 * file (a picked or handed-in content:// address, or a path in the app's own files), says how many pages it has, or
 * draws one page on white at the width Rust asks for and hands its pixels straight back. No logic here: Rust checks
 * the sizes first.
 */
public final class PlentyPdf {
    private PlentyPdf() {}

    private static ParcelFileDescriptor open(Context c, String address) throws Exception {
        if (address.startsWith("/")) {
            return ParcelFileDescriptor.open(new File(address), ParcelFileDescriptor.MODE_READ_ONLY);
        }
        ParcelFileDescriptor fd = c.getContentResolver().openFileDescriptor(Uri.parse(address), "r");
        if (fd == null) throw new java.io.FileNotFoundException();
        return fd;
    }

    /** Each page's size in points, width then height, for every page; -1 alone for a locked PDF; empty if unreadable. */
    public static int[] sizes(Context c, String address) {
        try (ParcelFileDescriptor fd = open(c, address); PdfRenderer r = new PdfRenderer(fd)) {
            int n = r.getPageCount();
            int[] out = new int[n * 2];
            for (int i = 0; i < n; i++) {
                try (PdfRenderer.Page p = r.openPage(i)) {
                    out[i * 2] = p.getWidth();
                    out[i * 2 + 1] = p.getHeight();
                }
            }
            return out;
        } catch (SecurityException e) {
            return new int[] {-1};
        } catch (Throwable t) {
            return new int[0];
        }
    }

    /** Page `index` drawn `width` by `height` pixels on white, as ARGB pixels row by row; null if it can't be. */
    public static int[] page(Context c, String address, int index, int width, int height) {
        try (ParcelFileDescriptor fd = open(c, address); PdfRenderer r = new PdfRenderer(fd)) {
            if (index < 0 || index >= r.getPageCount()) return null;
            Bitmap b = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
            try (PdfRenderer.Page p = r.openPage(index)) {
                b.eraseColor(Color.WHITE);
                p.render(b, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
            }
            int[] px = new int[width * height];
            b.getPixels(px, 0, width, 0, 0, width, height);
            b.recycle();
            return px;
        } catch (Throwable t) {
            return null;
        }
    }
}
