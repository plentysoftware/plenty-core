package org.plentysoftware.shell;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.nfc.NdefMessage;
import android.nfc.NdefRecord;
import android.nfc.NfcAdapter;
import android.nfc.Tag;
import android.nfc.tech.Ndef;
import android.nfc.tech.NdefFormatable;
import android.util.Log;

/**
 * NFC stickers (docs/SHELL.md "NFC"; plenty_shell::nfc): the link a sticker opened the app with (its own
 * "plenty-<app>:" scheme, through the manifest's NDEF_DISCOVERED filter), and writing one link to the next sticker
 * held to the phone while the app is open (reader mode). Nothing else on a sticker is read. No logic here.
 */
public final class PlentyNfc {
    static final String TAG = "PlentyNfc";
    private static volatile int result;
    private static String taken;

    private PlentyNfc() {}

    public static boolean available(Context c) {
        try {
            NfcAdapter a = NfcAdapter.getDefaultAdapter(c);
            return a != null && a.isEnabled();
        } catch (Throwable t) {
            return false;
        }
    }

    /** The link of the sticker the screen was opened with, once (null when it wasn't, or was already taken). */
    public static String takeLink(Activity a) {
        Intent i = a.getIntent();
        if (i == null || !NfcAdapter.ACTION_NDEF_DISCOVERED.equals(i.getAction())) return null;
        Uri data = i.getData();
        if (data == null) return null;
        String link = data.toString();
        String key = link + "@" + i.hashCode();
        synchronized (PlentyNfc.class) {
            if (key.equals(taken)) return null;
            taken = key;
        }
        return link;
    }

    public static int result() {
        return result;
    }

    public static void write(Activity a, String link) {
        result = 0;
        NfcAdapter adapter = NfcAdapter.getDefaultAdapter(a);
        if (adapter == null) {
            result = 2;
            return;
        }
        NdefMessage msg = new NdefMessage(new NdefRecord[] { NdefRecord.createUri(link) });
        int flags = NfcAdapter.FLAG_READER_NFC_A | NfcAdapter.FLAG_READER_NFC_B | NfcAdapter.FLAG_READER_NFC_F
            | NfcAdapter.FLAG_READER_NFC_V | NfcAdapter.FLAG_READER_NO_PLATFORM_SOUNDS;
        a.runOnUiThread(() -> {
            try {
                adapter.enableReaderMode(a, (Tag tag) -> {
                    result = writeTo(tag, msg) ? 1 : 2;
                    a.runOnUiThread(() -> {
                        try {
                            adapter.disableReaderMode(a);
                        } catch (Throwable ignored) {
                            // the screen went
                        }
                    });
                }, flags, null);
            } catch (Throwable t) {
                Log.w(TAG, "reader mode couldn't start", t);
                result = 2;
            }
        });
    }

    public static void cancel(Activity a) {
        NfcAdapter adapter = NfcAdapter.getDefaultAdapter(a);
        if (adapter == null) return;
        a.runOnUiThread(() -> {
            try {
                adapter.disableReaderMode(a);
            } catch (Throwable ignored) {
                // not waiting
            }
        });
    }

    private static boolean writeTo(Tag tag, NdefMessage msg) {
        try {
            Ndef ndef = Ndef.get(tag);
            if (ndef != null) {
                ndef.connect();
                try {
                    if (!ndef.isWritable() || ndef.getMaxSize() < msg.toByteArray().length) return false;
                    ndef.writeNdefMessage(msg);
                    return true;
                } finally {
                    ndef.close();
                }
            }
            NdefFormatable f = NdefFormatable.get(tag);
            if (f != null) {
                f.connect();
                try {
                    f.format(msg);
                    return true;
                } finally {
                    f.close();
                }
            }
        } catch (Throwable t) {
            Log.w(TAG, "the sticker couldn't be written", t);
        }
        return false;
    }
}
