package org.plentysoftware.shell;

import android.content.ContentProviderOperation;
import android.content.ContentProviderResult;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.util.Base64;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.Iterator;

/**
 * Android's content stores, row by row, for the app's Rust (docs/SHELL.md "Rows"): the contacts, the call log, the
 * SMS and MMS stores. Rust says which address, columns, rows and order; this passes them to Android's
 * ContentResolver and hands back JSON (blobs as base64). Only what the app's own permissions allow; nothing is kept
 * here or logged but the kind of failure and Android's words for it, with every digit hidden. No logic here: the shapes of contacts, texts and calls are the app's.
 */
public final class PlentyRows {
    static final String TAG = "PlentyRows";

    private PlentyRows() {}

    /**
     * Why the last {@link #query} on this thread gave nothing (Plenty Core 0.34.5): "" when it read rows, "not
     * there" when Android had no such store, else the failure's kind and Android's own words with every digit as #
     * (so no number or row of anyone's goes into a log), at most 200 characters.
     */
    private static final ThreadLocal<String> WHY = ThreadLocal.withInitial(() -> "");

    /** Why the last query on this thread gave nothing ("" when it didn't fail): plenty_shell::rows::query_why. */
    public static String lastFailure() {
        return WHY.get();
    }

    /** A failure as the log and Rust see it: its kind and its words, digits hidden, at most 200 characters. */
    static String why(Throwable e) {
        String words = e.getMessage() == null ? "" : e.getMessage().replaceAll("[0-9]", "#");
        String out = e.getClass().getSimpleName() + (words.isEmpty() ? "" : ": " + words);
        return out.length() > 200 ? out.substring(0, 200) : out;
    }

    private static String[] strings(JSONArray a) {
        if (a == null) return null;
        String[] out = new String[a.length()];
        for (int i = 0; i < a.length(); i++) out[i] = a.optString(i);
        return out;
    }

    private static ContentValues values(JSONObject o) {
        ContentValues v = new ContentValues();
        if (o == null) return v;
        Iterator<String> keys = o.keys();
        while (keys.hasNext()) {
            String k = keys.next();
            Object x = o.opt(k);
            if (x == null || x == JSONObject.NULL) v.putNull(k);
            else if (x instanceof Boolean) v.put(k, (Boolean) x ? 1 : 0);
            else if (x instanceof Integer) v.put(k, (Integer) x);
            else if (x instanceof Long) v.put(k, (Long) x);
            else if (x instanceof Number) v.put(k, ((Number) x).doubleValue());
            else if (x instanceof JSONObject && ((JSONObject) x).has("base64")) {
                v.put(k, Base64.decode(((JSONObject) x).optString("base64"), Base64.DEFAULT));
            } else v.put(k, x.toString());
        }
        return v;
    }

    /**
     * Reads rows: {"uri", "columns": [...], "where", "args": [...], "order", "max"} → [{column: value}], or null when
     * not allowed or the address isn't there.
     */
    public static String query(Context c, String json) {
        WHY.set("");
        try {
            JSONObject q = new JSONObject(json);
            int max = q.optInt("max", 5000);
            JSONArray out = new JSONArray();
            try (Cursor cur = c.getContentResolver().query(Uri.parse(q.getString("uri")), strings(q.optJSONArray("columns")),
                q.has("where") ? q.optString("where") : null, strings(q.optJSONArray("args")),
                q.has("order") ? q.optString("order") : null)) {
                if (cur == null) {
                    WHY.set("not there");
                    return null;
                }
                String[] names = cur.getColumnNames();
                while (cur.moveToNext() && out.length() < max) {
                    JSONObject row = new JSONObject();
                    for (int i = 0; i < names.length; i++) {
                        switch (cur.getType(i)) {
                            case Cursor.FIELD_TYPE_NULL: row.put(names[i], JSONObject.NULL); break;
                            case Cursor.FIELD_TYPE_INTEGER: row.put(names[i], cur.getLong(i)); break;
                            case Cursor.FIELD_TYPE_FLOAT: row.put(names[i], cur.getDouble(i)); break;
                            case Cursor.FIELD_TYPE_BLOB: row.put(names[i], Base64.encodeToString(cur.getBlob(i), Base64.NO_WRAP)); break;
                            default: row.put(names[i], cur.getString(i));
                        }
                    }
                    out.put(row);
                }
            }
            return out.toString();
        } catch (Exception e) {
            String why = why(e);
            WHY.set(why);
            Log.w(TAG, "rows couldn't be read: " + why);
            return null;
        }
    }

    /** Adds a row: {"uri", "values": {...}} → the new row's address, or "". */
    public static String insert(Context c, String json) {
        WHY.set("");
        try {
            JSONObject q = new JSONObject(json);
            Uri u = c.getContentResolver().insert(Uri.parse(q.getString("uri")), values(q.optJSONObject("values")));
            return u == null ? "" : u.toString();
        } catch (Exception e) {
            String why = why(e);
            WHY.set(why);
            Log.w(TAG, "a row couldn't be added: " + why);
            return "";
        }
    }

    /** Changes rows: {"uri", "values", "where", "args"} → how many, or -1. */
    public static int update(Context c, String json) {
        WHY.set("");
        try {
            JSONObject q = new JSONObject(json);
            return c.getContentResolver().update(Uri.parse(q.getString("uri")), values(q.optJSONObject("values")),
                q.has("where") ? q.optString("where") : null, strings(q.optJSONArray("args")));
        } catch (Exception e) {
            String why = why(e);
            WHY.set(why);
            Log.w(TAG, "rows couldn't be changed: " + why);
            return -1;
        }
    }

    /** Deletes rows: {"uri", "where", "args"} → how many, or -1. */
    public static int delete(Context c, String json) {
        WHY.set("");
        try {
            JSONObject q = new JSONObject(json);
            return c.getContentResolver().delete(Uri.parse(q.getString("uri")),
                q.has("where") ? q.optString("where") : null, strings(q.optJSONArray("args")));
        } catch (Exception e) {
            String why = why(e);
            WHY.set(why);
            Log.w(TAG, "rows couldn't be deleted: " + why);
            return -1;
        }
    }

    /**
     * Several changes at once, all or none: {"authority", "ops": [{"op": "insert"|"update"|"delete", "uri", "values",
     * "where", "args", "back": {column: index of an earlier op whose new id goes in}}]} → the new rows' addresses
     * (one per op, "" for changes), or null when it didn't go through. Used for contacts (a contact and its rows).
     */
    public static String batch(Context c, String json) {
        ContentProviderResult[] r = apply(c, json);
        if (r == null) return null;
        JSONArray out = new JSONArray();
        for (ContentProviderResult x : r) out.put(x.uri == null ? "" : x.uri.toString());
        return out.toString();
    }

    /**
     * As {@link #batch}, with what each op did (Plenty Core 0.35.1, C-T5): [{"uri", "count"}] one per op, the new row's
     * address for an insert ("" otherwise) and the rows it changed (-1 when Android didn't say), so an update that
     * changed nothing is seen; or null with the reason in {@link #lastFailure}, which is never empty.
     */
    public static String batchDone(Context c, String json) {
        ContentProviderResult[] r = apply(c, json);
        if (r == null) return null;
        try {
            JSONArray out = new JSONArray();
            for (ContentProviderResult x : r) {
                out.put(new JSONObject().put("uri", x.uri == null ? "" : x.uri.toString())
                    .put("count", x.count == null ? -1 : x.count));
            }
            return out.toString();
        } catch (Throwable e) {
            WHY.set(why(e));
            return null;
        }
    }

    /**
     * The batch itself: Android's answers, or null with the reason kept. Every failure is caught, an Error too (Plenty
     * Core 0.35.1, C-T5: two contacts weren't saved with "Android gave no reason"), and an op may let Android pause
     * between records ("yield": withYieldAllowed, C-T4), so a batch can be longer than Android's 500 ops between
     * pauses.
     */
    private static ContentProviderResult[] apply(Context c, String json) {
        WHY.set("");
        try {
            JSONObject q = new JSONObject(json);
            JSONArray ops = q.getJSONArray("ops");
            ArrayList<ContentProviderOperation> list = new ArrayList<>();
            for (int i = 0; i < ops.length(); i++) {
                JSONObject o = ops.getJSONObject(i);
                Uri u = Uri.parse(o.getString("uri"));
                String op = o.optString("op");
                ContentProviderOperation.Builder b = "insert".equals(op) ? ContentProviderOperation.newInsert(u)
                    : "update".equals(op) ? ContentProviderOperation.newUpdate(u) : ContentProviderOperation.newDelete(u);
                if (!"delete".equals(op)) b.withValues(values(o.optJSONObject("values")));
                if (o.has("where")) b.withSelection(o.optString("where"), strings(o.optJSONArray("args")));
                if (o.optBoolean("yield", false)) b.withYieldAllowed(true);
                JSONObject back = o.optJSONObject("back");
                if (back != null) {
                    Iterator<String> keys = back.keys();
                    while (keys.hasNext()) {
                        String k = keys.next();
                        b.withValueBackReference(k, back.optInt(k));
                    }
                }
                list.add(b.build());
            }
            ContentProviderResult[] r = c.getContentResolver().applyBatch(q.getString("authority"), list);
            if (r == null) {
                WHY.set("Android gave back nothing for the changes");
                return null;
            }
            return r;
        } catch (Throwable e) {
            // why, as query says it (Plenty Core 0.34.9; Talk's contact writes blamed the permission when it was
            // something else): rows::batch_why reads it
            String why = why(e);
            WHY.set(why.isEmpty() ? e.getClass().getName() : why);
            Log.w(TAG, "a batch didn't go through: " + why);
            return null;
        }
    }

    /** A stream's bytes as base64 (a contact's photo, an MMS picture), at most max bytes; null when it can't be read. */
    public static String read(Context c, String uri, int max) {
        try (InputStream in = c.getContentResolver().openInputStream(Uri.parse(uri))) {
            if (in == null) return null;
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[64 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
                if (out.size() > max) return null;
            }
            return Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP);
        } catch (Exception e) {
            Log.w(TAG, "a stream couldn't be read: " + e.getClass().getSimpleName());
            return null;
        }
    }

    /** Writes base64 bytes to a stream address (an MMS part, a contact's photo). */
    public static boolean write(Context c, String uri, String base64) {
        try (OutputStream out = c.getContentResolver().openOutputStream(Uri.parse(uri), "w")) {
            if (out == null) return false;
            out.write(Base64.decode(base64, Base64.DEFAULT));
            return true;
        } catch (Exception e) {
            Log.w(TAG, "a stream couldn't be written: " + e.getClass().getSimpleName());
            return false;
        }
    }
}
