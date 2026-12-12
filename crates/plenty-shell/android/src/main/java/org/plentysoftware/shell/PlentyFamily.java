package org.plentysoftware.shell;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.net.Uri;
import android.os.Binder;
import android.os.Bundle;
import android.util.Log;

/**
 * The family door (the Kotlin ConnectFamilyProvider, at the same content://<package>.plentyconnect address): other
 * Plenty apps on this phone ask through it whether this app is joined, for a one-time code, to join, sync, resync,
 * leave, or set the interval. This only carries the question to Rust with who asked (Android's word for it, read
 * before anything else), and Rust's answer back. No logic here (docs/SHELL.md).
 */
public final class PlentyFamily extends ContentProvider {
    private static native Bundle answer(android.content.Context context, String method, String arg, Bundle extras,
        String caller, int uid);

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public Bundle call(String method, String arg, Bundle extras) {
        String caller = getCallingPackage();
        int uid = Binder.getCallingUid();
        if (caller == null || getContext() == null) return null;
        long id = Binder.clearCallingIdentity();
        try {
            PlentyRust.load(getContext());
            return answer(getContext(), method, arg, extras, caller, uid);
        } catch (Throwable t) {
            Log.w("PlentyFamily", "the door couldn't answer", t);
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
