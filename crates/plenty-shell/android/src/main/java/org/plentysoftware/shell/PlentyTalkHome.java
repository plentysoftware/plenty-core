package org.plentysoftware.shell;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Binder;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.util.Log;

import org.json.JSONObject;

import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.OutputStream;

/**
 * The Talk family's shared private contacts and bin (Plenty Talk, Contacts, Phone and Messages), at the address the
 * Kotlin apps use (content://<package>.family, permission org.plentysoftware.permission.FAMILY, signature only), so a
 * family member still on 0.20.4 keeps reaching them while the four update one at a time. Every call is checked again
 * here (the caller must be signed with the same key), then handed to the app's Rust as event "home" ({"method",
 * "arg"}); the answer is Rust's JSON, as the Kotlin answered. No logic here.
 */
public class PlentyTalkHome extends ContentProvider {
    @Override
    public boolean onCreate() {
        return true;
    }

    private boolean trusted() {
        android.content.Context c = getContext();
        if (c == null) return false;
        int uid = Binder.getCallingUid();
        if (uid == android.os.Process.myUid()) return true;
        PackageManager pm = c.getPackageManager();
        return pm.checkSignatures(uid, android.os.Process.myUid()) == PackageManager.SIGNATURE_MATCH;
    }

    @Override
    public Bundle call(String method, String arg, Bundle extras) {
        if (!trusted() || getContext() == null) return null;
        try {
            String answer = PlentyTelecom.tell(getContext(), "home", new JSONObject()
                .put("method", method == null ? "" : method)
                .put("arg", arg == null ? JSONObject.NULL : arg).toString());
            Bundle b = new Bundle();
            if (!answer.isEmpty()) b.putString("json", answer);
            return b;
        } catch (Exception e) {
            Log.w("PlentyTalkHome", "the family's contacts couldn't answer: " + e.getClass().getSimpleName());
            return null;
        }
    }

    /** The streams the Kotlin apps read (contacts and groups lists, the bin): Rust's answer to "read:<path>". */
    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if (!trusted() || getContext() == null) throw new FileNotFoundException();
        if (mode != null && mode.contains("w")) {
            // the Kotlin home's bin is written with "wt": hand the words to Rust once they're all there
            try {
                ParcelFileDescriptor[] pipe = ParcelFileDescriptor.createPipe();
                final String path = uri.getPath() == null ? "" : uri.getPath();
                final android.content.Context c = getContext();
                new Thread(() -> {
                    try (java.io.InputStream in = new ParcelFileDescriptor.AutoCloseInputStream(pipe[0])) {
                        java.io.ByteArrayOutputStream buf = new java.io.ByteArrayOutputStream();
                        byte[] chunk = new byte[16 * 1024];
                        int n;
                        while ((n = in.read(chunk)) > 0) buf.write(chunk, 0, n);
                        byte[] all = buf.toByteArray();
                        PlentyTelecom.tell(c, "home", new JSONObject().put("method", "write:" + path)
                            .put("arg", new String(all, java.nio.charset.StandardCharsets.UTF_8)).toString());
                    } catch (Exception e) {
                        Log.w("PlentyTalkHome", "a write couldn't be read");
                    }
                }).start();
                return pipe[1];
            } catch (IOException e) {
                throw new FileNotFoundException();
            }
        }
        String text;
        try {
            text = PlentyTelecom.tell(getContext(), "home", new JSONObject().put("method", "read:" + uri.getPath()).toString());
        } catch (Exception e) {
            throw new FileNotFoundException();
        }
        try {
            ParcelFileDescriptor[] pipe = ParcelFileDescriptor.createPipe();
            final byte[] bytes = text.getBytes(java.nio.charset.StandardCharsets.UTF_8);
            new Thread(() -> {
                try (OutputStream out = new ParcelFileDescriptor.AutoCloseOutputStream(pipe[1])) {
                    out.write(bytes);
                } catch (IOException ignored) {
                    // the reader went away
                }
            }).start();
            return pipe[0];
        } catch (IOException e) {
            throw new FileNotFoundException();
        }
    }

    @Override public Cursor query(Uri uri, String[] p, String s, String[] a, String o) { return null; }
    @Override public String getType(Uri uri) { return null; }
    @Override public Uri insert(Uri uri, ContentValues values) { return null; }
    @Override public int delete(Uri uri, String s, String[] a) { return 0; }
    @Override public int update(Uri uri, ContentValues v, String s, String[] a) { return 0; }
}
