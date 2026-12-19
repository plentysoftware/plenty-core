package org.plentysoftware.shell;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.net.Uri;
import android.util.Log;

import androidx.core.content.FileProvider;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.util.List;

/**
 * Open with, and remember (Plenty Core 0.34.0, plan 2.10; CAM-07, WAL-06, WAR-03): the apps on the phone that open
 * something, and opening it in the one the person chose. Which one is Rust's choice (plenty_shell::apps::choose: the
 * kept choice, else a Plenty app first); no logic here.
 */
public final class PlentyOpenWith {
    private PlentyOpenWith() {}

    private static Intent intent(Context c, String action, String address, String mime) {
        Intent i = new Intent(action);
        Uri u = null;
        if (address != null && !address.isEmpty()) {
            if (address.startsWith("/")) {
                // a file of the app's own, through its FileProvider (its plenty_file_paths must cover it)
                u = FileProvider.getUriForFile(c, c.getPackageName() + ".plentyfiles", new File(address));
            } else {
                u = Uri.parse(address);
            }
        }
        boolean typed = mime != null && !mime.isEmpty();
        if (u != null && typed) i.setDataAndType(u, mime);
        else if (u != null) i.setData(u);
        else if (typed) i.setType(mime);
        if (u != null) i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        return i;
    }

    /** The apps that answer {@code action} for the address and kind, as JSON [{"package","label"}]; "[]" for none. */
    public static String handlers(Context c, String action, String address, String mime) {
        JSONArray out = new JSONArray();
        try {
            PackageManager pm = c.getPackageManager();
            List<ResolveInfo> found = pm.queryIntentActivities(intent(c, action, address, mime), PackageManager.MATCH_DEFAULT_ONLY);
            for (ResolveInfo r : found) {
                if (r.activityInfo == null) continue;
                String pkg = r.activityInfo.packageName;
                if (c.getPackageName().equals(pkg)) continue;
                JSONObject o = new JSONObject();
                o.put("package", pkg);
                CharSequence label = r.loadLabel(pm);
                o.put("label", label == null ? pkg : label.toString());
                out.put(o);
            }
        } catch (Throwable t) {
            Log.w("PlentyOpenWith", "the apps couldn't be listed: " + t.getClass().getSimpleName());
        }
        return out.toString();
    }

    /** Opens it in {@code pkg}; false when that app can't. */
    public static boolean open(Activity a, String action, String address, String mime, String pkg) {
        try {
            Intent i = intent(a, action, address, mime);
            if (pkg != null && !pkg.isEmpty()) i.setPackage(pkg);
            a.startActivity(i);
            return true;
        } catch (Throwable t) {
            Log.w("PlentyOpenWith", "it couldn't be opened: " + t.getClass().getSimpleName());
            return false;
        }
    }
}
