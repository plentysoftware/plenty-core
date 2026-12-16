package org.plentysoftware.shell;

import android.app.Activity;
import android.content.Context;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import android.print.PrintManager;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Printing a PDF Rust made (Plenty Notes' Print; Declan's yes, 14 December 2026): Android's print service gets the
 * file as it is, and the person picks a printer or Save as PDF there. Nothing is drawn here.
 */
public final class PlentyPrint {
    private PlentyPrint() {}

    /** Whether the phone has a print service at all. */
    public static boolean available(Context c) {
        return c.getSystemService(Context.PRINT_SERVICE) != null;
    }

    /** Opens Android's print screen for the PDF at {@code path}, named {@code name}. False when there's no print service. */
    public static boolean print(final Activity a, final String path, final String name) {
        final PrintManager pm = (PrintManager) a.getSystemService(Context.PRINT_SERVICE);
        if (pm == null) return false;
        final File file = new File(path);
        a.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    // A4 (Letter in the US and Canada) to start with: an index card was the print screen's choice
                    // when the first printer listed was a photo printer
                    String country = java.util.Locale.getDefault().getCountry();
                    PrintAttributes.MediaSize size = ("US".equals(country) || "CA".equals(country))
                            ? PrintAttributes.MediaSize.NA_LETTER : PrintAttributes.MediaSize.ISO_A4;
                    PrintAttributes attrs = new PrintAttributes.Builder().setMediaSize(size).build();
                    pm.print(name, new Adapter(file, name), attrs);
                } catch (RuntimeException ignored) {
                    // the print service went away: nothing printed, nothing broken
                }
            }
        });
        return true;
    }

    private static final class Adapter extends PrintDocumentAdapter {
        private final File file;
        private final String name;

        Adapter(File file, String name) {
            this.file = file;
            this.name = name;
        }

        @Override
        public void onLayout(PrintAttributes oldAttributes, PrintAttributes newAttributes, CancellationSignal cancel,
                             LayoutResultCallback callback, Bundle extras) {
            if (cancel.isCanceled()) {
                callback.onLayoutCancelled();
                return;
            }
            callback.onLayoutFinished(new PrintDocumentInfo.Builder(name)
                    .setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).build(), true);
        }

        @Override
        public void onWrite(PageRange[] pages, ParcelFileDescriptor destination, CancellationSignal cancel,
                            WriteResultCallback callback) {
            byte[] buf = new byte[64 * 1024];
            try (InputStream in = new FileInputStream(file);
                 OutputStream out = new FileOutputStream(destination.getFileDescriptor())) {
                int n;
                while ((n = in.read(buf)) >= 0) {
                    if (cancel.isCanceled()) {
                        callback.onWriteCancelled();
                        return;
                    }
                    out.write(buf, 0, n);
                }
                callback.onWriteFinished(new PageRange[]{PageRange.ALL_PAGES});
            } catch (Exception e) {
                callback.onWriteFailed(e.getMessage());
            }
        }
    }
}
