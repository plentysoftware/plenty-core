package org.plentysoftware.shell;

import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Context;
import android.os.Build;
import android.os.PersistableBundle;

/**
 * Copying something sensitive (a code, a password, a card number) and clearing it again
 * (plenty_shell::files::copy_sensitive and clear_copied; the timer is Rust's, plenty_privacy::clipboard). A
 * sensitive copy is marked so Android's own preview doesn't show it. Clearing only happens when the clipboard still
 * holds this app's copy, so something the person copied since is never lost.
 */
public final class PlentyClip {
    private PlentyClip() {}

    private static volatile String ourLabel;
    private static volatile long ourStamp;

    /** Copies text marked sensitive. False when it couldn't. */
    public static boolean copySensitive(Context c, String label, String text) {
        try {
            ClipboardManager cm = (ClipboardManager) c.getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm == null) return false;
            ClipData clip = ClipData.newPlainText(label, text);
            PersistableBundle extras = new PersistableBundle();
            // ClipDescription.EXTRA_IS_SENSITIVE (Android 13), read by earlier keyboards under the same name
            extras.putBoolean("android.content.extra.IS_SENSITIVE", true);
            clip.getDescription().setExtras(extras);
            cm.setPrimaryClip(clip);
            ourLabel = label;
            ClipDescription d = cm.getPrimaryClipDescription();
            ourStamp = (d != null && Build.VERSION.SDK_INT >= 26) ? d.getTimestamp() : 0;
            return true;
        } catch (Throwable t) {
            return false;
        }
    }

    /**
     * Clears the clipboard if it still holds this app's copy. 1: cleared; 0: something else is there now (nothing
     * done); -1: Android didn't let the app look (it's in the background), so try again when it's in front.
     */
    @SuppressWarnings("deprecation")
    public static int clearCopied(Context c) {
        try {
            ClipboardManager cm = (ClipboardManager) c.getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm == null || ourLabel == null) return 0;
            ClipDescription d = cm.getPrimaryClipDescription();
            if (d == null) return cm.hasPrimaryClip() ? -1 : 0;
            boolean ours = ourLabel.contentEquals(d.getLabel() == null ? "" : d.getLabel())
                    && (Build.VERSION.SDK_INT < 26 || ourStamp == 0 || d.getTimestamp() == ourStamp);
            if (!ours) {
                ourLabel = null;
                return 0;
            }
            if (Build.VERSION.SDK_INT >= 28) cm.clearPrimaryClip();
            else cm.setPrimaryClip(ClipData.newPlainText("", ""));
            ourLabel = null;
            return 1;
        } catch (Throwable t) {
            return -1;
        }
    }
}
