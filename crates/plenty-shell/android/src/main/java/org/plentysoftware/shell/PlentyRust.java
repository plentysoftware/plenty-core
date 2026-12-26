package org.plentysoftware.shell;

import android.content.Context;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;

/** Loads the app's Rust library (named in its manifest) so a class Android started itself can call into it. */
final class PlentyRust {
    private PlentyRust() {}

    static void load(Context c) throws PackageManager.NameNotFoundException {
        ApplicationInfo info = c.getPackageManager().getApplicationInfo(c.getPackageName(), PackageManager.GET_META_DATA);
        String lib = info.metaData != null ? info.metaData.getString("org.plentysoftware.rust_lib") : null;
        // an app without the meta-data: the library its NativeActivity names (Plenty Core 0.34.9, so App lock's
        // Lock again after hears Android's Start in every app)
        if (lib == null && c instanceof android.app.Activity) {
            android.content.pm.ActivityInfo ai = c.getPackageManager().getActivityInfo(
                ((android.app.Activity) c).getComponentName(), PackageManager.GET_META_DATA);
            lib = ai.metaData != null ? ai.metaData.getString("android.app.lib_name") : null;
        }
        if (lib != null) System.loadLibrary(lib);
    }
}
