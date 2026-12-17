package org.plentysoftware.shell;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.nfc.NdefMessage;
import android.nfc.NdefRecord;
import android.nfc.NfcAdapter;
import android.nfc.Tag;
import android.nfc.FormatException;
import android.nfc.TagLostException;
import android.nfc.tech.IsoDep;
import android.nfc.tech.MifareClassic;
import android.nfc.tech.MifareUltralight;
import android.nfc.tech.Ndef;
import android.nfc.tech.NdefFormatable;
import android.os.Parcelable;
import android.util.Log;

/**
 * NFC stickers (docs/SHELL.md "NFC"; plenty_shell::nfc): the link a sticker opened the app with (its own
 * "plenty-<app>:" scheme, through the manifest's NDEF_DISCOVERED filter), and writing one link to the next sticker
 * held to the phone while the app is open (reader mode). Nothing else on a sticker is read. No logic here.
 *
 * Plenty Code Scanner (branch codes-core): any tag read while the app is open, as one line
 * "kind|size|used|writable|idhex|ndefhex"; any NDEF message written (hex), formatting an empty tag and locking it
 * when asked; the outcome as "wait", "done used size", "small size", "locked", "moved" or "failed". Plenty Code
 * Scanner's Rust reads the records (plenty_codes::ndef).
 */
public final class PlentyNfc {
    static final String TAG = "PlentyNfc";
    private static volatile int result;
    private static String taken;

    private static volatile String tagLine;
    private static volatile String outcome = "failed";
    private static String takenMessage;

    private PlentyNfc() {}

    public static boolean hasNfc(Context c) {
        try {
            return NfcAdapter.getDefaultAdapter(c) != null;
        } catch (Throwable t) {
            return false;
        }
    }

    private static final int FLAGS = NfcAdapter.FLAG_READER_NFC_A | NfcAdapter.FLAG_READER_NFC_B
        | NfcAdapter.FLAG_READER_NFC_F | NfcAdapter.FLAG_READER_NFC_V | NfcAdapter.FLAG_READER_NO_PLATFORM_SOUNDS;

    static String hex(byte[] b) {
        if (b == null) return "";
        StringBuilder sb = new StringBuilder(b.length * 2);
        for (byte x : b) sb.append(String.format("%02x", x & 0xff));
        return sb.toString();
    }

    static byte[] unhex(String s) {
        int n = s.length() / 2;
        byte[] out = new byte[n];
        for (int i = 0; i < n; i++) out[i] = (byte) Integer.parseInt(s.substring(2 * i, 2 * i + 2), 16);
        return out;
    }

    private static String kind(Tag tag) {
        try {
            MifareUltralight u = MifareUltralight.get(tag);
            if (u != null) {
                Ndef n = Ndef.get(tag);
                int max = n != null ? n.getMaxSize() : 0;
                if (max >= 860) return "NTAG216";
                if (max >= 490) return "NTAG215";
                if (max >= 130) return "NTAG213";
                return "MIFARE Ultralight";
            }
            if (MifareClassic.get(tag) != null) return "MIFARE Classic";
            if (IsoDep.get(tag) != null) return "ISO-DEP";
        } catch (Throwable ignored) {
            // the tag went
        }
        return "NFC tag";
    }

    static String describe(Tag tag) {
        int size = 0, used = 0;
        boolean writable = false;
        byte[] msg = new byte[0];
        Ndef ndef = Ndef.get(tag);
        if (ndef != null) {
            try {
                ndef.connect();
                size = ndef.getMaxSize();
                writable = ndef.isWritable();
                NdefMessage m = ndef.getNdefMessage();
                if (m != null) msg = m.toByteArray();
            } catch (Throwable t) {
                NdefMessage m = ndef.getCachedNdefMessage();
                if (m != null) msg = m.toByteArray();
            } finally {
                try {
                    ndef.close();
                } catch (Throwable ignored) {
                    // closed
                }
            }
        } else if (NdefFormatable.get(tag) != null) {
            writable = true;
        }
        used = msg.length;
        return kind(tag) + "|" + size + "|" + used + "|" + (writable ? "1" : "0") + "|" + hex(tag.getId()) + "|" + hex(msg);
    }

    public static void startReading(Activity a) {
        NfcAdapter adapter = NfcAdapter.getDefaultAdapter(a);
        if (adapter == null) return;
        a.runOnUiThread(() -> {
            try {
                adapter.enableReaderMode(a, (Tag tag) -> tagLine = describe(tag), FLAGS, null);
            } catch (Throwable t) {
                Log.w(TAG, "reader mode couldn't start", t);
            }
        });
    }

    public static void stopReading(Activity a) {
        cancel(a);
    }

    public static String takeTag() {
        String t = tagLine;
        tagLine = null;
        return t;
    }

    /** The NDEF message (hex) of the tag the screen was opened with, once. */
    public static String takeMessage(Activity a) {
        Intent i = a.getIntent();
        if (i == null || !NfcAdapter.ACTION_NDEF_DISCOVERED.equals(i.getAction())) return null;
        Parcelable[] raw = i.getParcelableArrayExtra(NfcAdapter.EXTRA_NDEF_MESSAGES);
        if (raw == null || raw.length == 0 || !(raw[0] instanceof NdefMessage)) return null;
        String key = "msg@" + i.hashCode();
        synchronized (PlentyNfc.class) {
            if (key.equals(takenMessage)) return null;
            takenMessage = key;
        }
        return hex(((NdefMessage) raw[0]).toByteArray());
    }

    public static String outcome() {
        return outcome;
    }

    public static void writeMessage(Activity a, String hexMsg, boolean lock) {
        outcome = "wait";
        NfcAdapter adapter = NfcAdapter.getDefaultAdapter(a);
        final NdefMessage msg;
        try {
            msg = new NdefMessage(unhex(hexMsg));
        } catch (Throwable t) {
            outcome = "failed";
            return;
        }
        if (adapter == null) {
            outcome = "failed";
            return;
        }
        a.runOnUiThread(() -> {
            try {
                adapter.enableReaderMode(a, (Tag tag) -> {
                    outcome = writeAny(tag, msg, lock);
                    a.runOnUiThread(() -> {
                        try {
                            adapter.disableReaderMode(a);
                        } catch (Throwable ignored) {
                            // the screen went
                        }
                    });
                }, FLAGS, null);
            } catch (Throwable t) {
                Log.w(TAG, "reader mode couldn't start", t);
                outcome = "failed";
            }
        });
    }

    private static String writeAny(Tag tag, NdefMessage msg, boolean lock) {
        int len = msg.toByteArray().length;
        try {
            Ndef ndef = Ndef.get(tag);
            if (ndef != null) {
                ndef.connect();
                try {
                    if (!ndef.isWritable()) return "locked";
                    int size = ndef.getMaxSize();
                    if (size < len) return "small " + size;
                    ndef.writeNdefMessage(msg);
                    if (lock && ndef.canMakeReadOnly()) ndef.makeReadOnly();
                    return "done " + len + " " + size;
                } finally {
                    ndef.close();
                }
            }
            NdefFormatable f = NdefFormatable.get(tag);
            if (f != null) {
                f.connect();
                try {
                    if (lock) f.formatReadOnly(msg);
                    else f.format(msg);
                    return "done " + len + " 0";
                } finally {
                    f.close();
                }
            }
        } catch (TagLostException t) {
            return "moved";
        } catch (FormatException | java.io.IOException t) {
            Log.w(TAG, "the tag couldn't be written", t);
            return "moved";
        } catch (Throwable t) {
            Log.w(TAG, "the tag couldn't be written", t);
        }
        return "failed";
    }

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
