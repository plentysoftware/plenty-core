package org.plentysoftware.shell;

import android.content.ActivityNotFoundException;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.util.Log;

/**
 * A shortcut into another app (Plenty Core 0.35.0, the Standard 5.0.1's family rule; plenty_shell::apps::hand_to):
 * the Plenty app first when it's on the phone and answers, otherwise whatever app Android offers, through its own
 * chooser. A feature that needs one Plenty app is hidden by the app instead. No logic here.
 */
public final class PlentyHandTo {
    static final String TAG = "PlentyHandTo";

    private PlentyHandTo() {}

    /** 1 a Plenty app took it, 2 Android's chooser opened, 0 nothing could open it. */
    public static int open(Context c, String prefer, String action, String uri, String mime, String title) {
        Intent i = new Intent(action);
        boolean hasUri = uri != null && !uri.isEmpty();
        boolean hasMime = mime != null && !mime.isEmpty();
        if (hasUri && hasMime) i.setDataAndType(Uri.parse(uri), mime);
        else if (hasUri) i.setData(Uri.parse(uri));
        else if (hasMime) i.setType(mime);
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        PackageManager pm = c.getPackageManager();
        if (prefer != null && !prefer.isEmpty()) {
            for (String p : prefer.split(",")) {
                if (p.isEmpty()) continue;
                i.setPackage(p);
                try {
                    if (pm.resolveActivity(i, 0) != null) {
                        c.startActivity(i);
                        return 1;
                    }
                } catch (Exception e) {
                    Log.w(TAG, "a Plenty app couldn't take it: " + e.getClass().getSimpleName());
                }
            }
            i.setPackage(null);
        }
        try {
            Intent chooser = Intent.createChooser(i, title == null ? "" : title);
            chooser.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            c.startActivity(chooser);
            return 2;
        } catch (ActivityNotFoundException e) {
            return 0;
        } catch (Exception e) {
            Log.w(TAG, "Android's chooser couldn't open: " + e.getClass().getSimpleName());
            return 0;
        }
    }
}
