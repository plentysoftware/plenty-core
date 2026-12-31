package org.plentysoftware.shell;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import dalvik.system.BaseDexClassLoader;

/**
 * Gets the screen's start ready off its thread (Plenty Core 0.35.3). Android makes an app's providers before its
 * screen, so this one (asked for first, initOrder) starts a thread that finds the app's Rust library inside its APK.
 * Finding it opens the APK and reads its list of files; done once, the class loader keeps that list, so when the
 * screen (NativeActivity) looks for the same library a moment later it doesn't read the APK on the screen's thread
 * (StrictMode counted ten disk reads there in Plenty Connect's debug build, all from that one lookup). If the screen
 * comes first, it simply waits for the thread's lookup instead of making its own. Serves nothing: not exported, and
 * every question gets no answer. No logic here (docs/SHELL.md "PlentyStart").
 */
public final class PlentyStart extends ContentProvider {
    @Override
    public boolean onCreate() {
        final Context c = getContext();
        if (c == null) return true;
        Thread t = new Thread(() -> warm(c), "plenty-start");
        t.setDaemon(true);
        t.start();
        return true;
    }

    /** Finds the app's library once, off the screen's thread; any failure just leaves the screen's own lookup. */
    private static void warm(Context c) {
        try {
            ClassLoader loader = c.getClassLoader();
            if (!(loader instanceof BaseDexClassLoader)) return;
            ApplicationInfo info = c.getPackageManager().getApplicationInfo(c.getPackageName(), PackageManager.GET_META_DATA);
            String lib = info.metaData != null ? info.metaData.getString("org.plentysoftware.rust_lib") : null;
            // an app without the meta-data: a name no library has, so every place the loader looks in gets read once
            ((BaseDexClassLoader) loader).findLibrary(lib != null ? lib : "plenty-start-no-such-library");
        } catch (RuntimeException | PackageManager.NameNotFoundException e) {
            // the screen's own lookup still works as it did before
        }
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] args, String order) {
        return null;
    }

    @Override
    public String getType(Uri uri) {
        return null;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String selection, String[] args) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] args) {
        return 0;
    }
}
