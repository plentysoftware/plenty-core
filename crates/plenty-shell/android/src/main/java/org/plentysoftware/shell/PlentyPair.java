package org.plentysoftware.shell;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Binder;
import android.os.Bundle;
import android.util.Log;

/**
 * Pair once for the whole phone (the Kotlin PlentyPairProvider, at the same content://<package>.plentypair address):
 * other Plenty apps here see and remove this app's pairings. Android checks the SHARE_PAIR permission; this reads
 * whether the caller holds it and who they are (before anything else), and Rust checks them and answers. No logic
 * here (docs/SHELL.md).
 */
public final class PlentyPair extends ContentProvider {
    private static native Bundle answer(Context context, String method, String arg, String caller, boolean permitted);

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public Bundle call(String method, String arg, Bundle extras) {
        Context c = getContext();
        String caller = getCallingPackage();
        if (c == null || caller == null) return null;
        boolean permitted = c.checkCallingPermission("org.plentysoftware.permission.SHARE_PAIR")
            == PackageManager.PERMISSION_GRANTED;
        long id = Binder.clearCallingIdentity();
        try {
            PlentyRust.load(c);
            return answer(c, method, arg, caller, permitted);
        } catch (Throwable t) {
            Log.w("PlentyPair", "the door couldn't answer", t);
            return null;
        } finally {
            Binder.restoreCallingIdentity(id);
        }
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] args, String sort) {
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
