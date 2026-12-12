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
        if (lib != null) System.loadLibrary(lib);
    }
}
