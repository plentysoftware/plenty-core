package org.plentysoftware.shell;

import android.content.ComponentName;
import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.pm.PackageManager;
import android.content.pm.ProviderInfo;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.Binder;
import android.text.TextUtils;
import android.util.Log;

/**
 * A read-only table for other Plenty apps (docs/SHELL.md "A table for other Plenty apps"): To Do's "today" door that
 * Clock's read-out reads. The app declares this provider at its older address, guarded by a signature-only read
 * permission; a query asks the app's Rust (plenty_table) for the rows of the path and hands them back as a cursor.
 * Nothing can be added, changed or removed; and with no read permission in the manifest it answers nothing at all.
 * The type comes from the manifest (meta-data org.plentysoftware.table_type). No logic here.
 */
public class PlentyTable extends ContentProvider {
    private static final char SEP = '\u001f';

    private static native String[] rows(android.content.Context context, String path);

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] args, String sort) {
        if (getContext() == null || TextUtils.isEmpty(getReadPermission())) return null;
        String path = TextUtils.join("/", uri.getPathSegments());
        String[] lines;
        long id = Binder.clearCallingIdentity();
        try {
            PlentyRust.load(getContext());
            lines = rows(getContext(), path);
        } catch (Throwable t) {
            Log.w("PlentyTable", "the table couldn't be read", t);
            return null;
        } finally {
            Binder.restoreCallingIdentity(id);
        }
        if (lines == null || lines.length == 0) return null;
        String[] columns = split(lines[0]);
        MatrixCursor cursor = new MatrixCursor(columns);
        for (int i = 1; i < lines.length; i++) {
            String[] cells = split(lines[i]);
            if (cells.length != columns.length) continue;
            Object[] row = new Object[cells.length];
            for (int k = 0; k < cells.length; k++) {
                String c = cells[k];
                if (c.equals("n")) {
                    row[k] = null;
                } else if (c.startsWith("i")) {
                    try {
                        row[k] = Long.parseLong(c.substring(1));
                    } catch (NumberFormatException e) {
                        row[k] = 0L;
                    }
                } else {
                    row[k] = c.isEmpty() ? "" : c.substring(1);
                }
            }
            cursor.addRow(row);
        }
        return cursor;
    }

    private static String[] split(String line) {
        return TextUtils.split(line, String.valueOf(SEP));
    }

    @Override
    public String getType(Uri uri) {
        try {
            if (getContext() == null) return null;
            ProviderInfo info = getContext().getPackageManager().getProviderInfo(
                new ComponentName(getContext(), getClass()), PackageManager.GET_META_DATA);
            return info.metaData != null ? info.metaData.getString("org.plentysoftware.table_type") : null;
        } catch (Exception e) {
            return null;
        }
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
