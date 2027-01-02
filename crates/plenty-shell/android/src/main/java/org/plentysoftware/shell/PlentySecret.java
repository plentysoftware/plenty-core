package org.plentysoftware.shell;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;

import android.security.keystore.KeyPermanentlyInvalidatedException;

import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.security.UnrecoverableEntryException;
import java.util.Arrays;

import javax.crypto.AEADBadTagException;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * A secret (the backup password) sealed by a Keystore AES key that never leaves the Keystore, kept in the app's own
 * preferences: the Kotlin PlentyBackupLock's format exactly (12-byte IV then AES-GCM, base64 without wrapping), so a
 * password set by an old app carries over. No logic here beyond Android's calls.
 */
public final class PlentySecret {
    private PlentySecret() {}

    private static SecretKey key(String alias) throws Exception {
        KeyStore ks = KeyStore.getInstance("AndroidKeyStore");
        ks.load(null);
        KeyStore.Entry e = ks.getEntry(alias, null);
        if (e instanceof KeyStore.SecretKeyEntry) return ((KeyStore.SecretKeyEntry) e).getSecretKey();
        KeyGenerator gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        gen.init(new KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        return gen.generateKey();
    }

    private static SharedPreferences prefs(Context c, String file) {
        return c.getSharedPreferences(file, Context.MODE_PRIVATE);
    }

    public static boolean has(Context c, String file, String pref) {
        return prefs(c, file).contains(pref);
    }

    /** Seals and keeps `value`, or forgets it when null. False if the Keystore refused. */
    public static boolean set(Context c, String file, String alias, String pref, String value) {
        if (value == null) {
            prefs(c, file).edit().remove(pref).apply();
            return true;
        }
        try {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key(alias));
            byte[] plain = value.getBytes(StandardCharsets.UTF_8);
            byte[] body = cipher.doFinal(plain);
            Arrays.fill(plain, (byte) 0);
            byte[] iv = cipher.getIV();
            byte[] sealed = new byte[iv.length + body.length];
            System.arraycopy(iv, 0, sealed, 0, iv.length);
            System.arraycopy(body, 0, sealed, iv.length, body.length);
            prefs(c, file).edit().putString(pref, Base64.encodeToString(sealed, Base64.NO_WRAP)).apply();
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** The secret, or null when none is kept or it can't be opened. */
    public static String get(Context c, String file, String alias, String pref) {
        String kept = prefs(c, file).getString(pref, null);
        if (kept == null) return null;
        try {
            byte[] sealed = Base64.decode(kept, Base64.NO_WRAP);
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, key(alias), new GCMParameterSpec(128, sealed, 0, 12));
            byte[] plain = cipher.doFinal(sealed, 12, sealed.length - 12);
            String s = new String(plain, StandardCharsets.UTF_8);
            Arrays.fill(plain, (byte) 0);
            return s;
        } catch (Exception e) {
            return null;
        }
    }

    /** Seals bytes with the Keystore key `alias` (12-byte IV then AES-GCM: the Kotlin SyncStore's files); null if refused. */
    public static byte[] sealBytes(String alias, byte[] plain) {
        try {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key(alias));
            byte[] body = cipher.doFinal(plain);
            byte[] iv = cipher.getIV();
            byte[] sealed = new byte[iv.length + body.length];
            System.arraycopy(iv, 0, sealed, 0, iv.length);
            System.arraycopy(body, 0, sealed, iv.length, body.length);
            return sealed;
        } catch (Exception e) {
            return null;
        }
    }

    /**
     * Lock the data on this phone (Plenty Core 0.35.0, C4): the app's own data key, 32 random bytes made once on this
     * phone and kept wrapped by the Keystore key "plenty_data_lock", which never leaves the Keystore (so a copy of the
     * phone's storage can't open it). Written with commit(), so a key handed out is always the one kept. Null when the
     * Keystore refuses; a kept key is never replaced.
     */
    public static byte[] dataKey(Context c) {
        SharedPreferences p = prefs(c, "plenty_secrets");
        String kept = p.getString("plenty_data_key", null);
        if (kept != null) {
            try {
                return openBytes("plenty_data_lock", Base64.decode(kept, Base64.NO_WRAP));
            } catch (IllegalArgumentException e) {
                return null;
            }
        }
        byte[] k = new byte[32];
        new java.security.SecureRandom().nextBytes(k);
        byte[] sealed = sealBytes("plenty_data_lock", k);
        if (sealed == null) return null;
        if (!p.edit().putString("plenty_data_key", Base64.encodeToString(sealed, Base64.NO_WRAP)).commit()) return null;
        return k;
    }

    /** dataKeyState: the kept data key opens. */
    public static final int KEY_OPEN = 0;
    /** dataKeyState: no data key kept yet (dataKey makes one). */
    public static final int KEY_FRESH = 1;
    /** dataKeyState: gone for good (the Keystore key missing or invalidated: a new phone, a restore, a reset). */
    public static final int KEY_GONE = 2;
    /** dataKeyState: the Keystore failed just now for another reason; try again later, change nothing. */
    public static final int KEY_FAILING = 3;

    /**
     * Whether the kept data key opens, without making anything (dataKey makes a Keystore key when it's missing).
     * Only KEY_GONE means the key can never open again.
     */
    public static int dataKeyState(Context c) {
        String kept = prefs(c, "plenty_secrets").getString("plenty_data_key", null);
        if (kept == null) return KEY_FRESH;
        byte[] sealed;
        try {
            sealed = Base64.decode(kept, Base64.NO_WRAP);
        } catch (IllegalArgumentException e) {
            return KEY_GONE;
        }
        if (sealed.length < 28) return KEY_GONE;
        try {
            KeyStore ks = KeyStore.getInstance("AndroidKeyStore");
            ks.load(null);
            if (!ks.containsAlias("plenty_data_lock")) return KEY_GONE;
            KeyStore.Entry e = ks.getEntry("plenty_data_lock", null);
            if (!(e instanceof KeyStore.SecretKeyEntry)) return KEY_GONE;
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, ((KeyStore.SecretKeyEntry) e).getSecretKey(),
                    new GCMParameterSpec(128, sealed, 0, 12));
            byte[] k = cipher.doFinal(sealed, 12, sealed.length - 12);
            Arrays.fill(k, (byte) 0);
            return KEY_OPEN;
        } catch (KeyPermanentlyInvalidatedException | AEADBadTagException | UnrecoverableEntryException e) {
            return KEY_GONE;
        } catch (Exception e) {
            return KEY_FAILING;
        }
    }

    /**
     * After KEY_GONE: the kept data key moved aside (plenty_data_key_old_<stamp>, never deleted) and the dead
     * Keystore key removed, so the next dataKey makes a new one. False if that couldn't be kept.
     */
    public static boolean dataKeyStartAgain(Context c, String stamp) {
        SharedPreferences p = prefs(c, "plenty_secrets");
        String kept = p.getString("plenty_data_key", null);
        SharedPreferences.Editor ed = p.edit();
        if (kept != null) ed.putString("plenty_data_key_old_" + stamp, kept);
        if (!ed.remove("plenty_data_key").commit()) return false;
        try {
            KeyStore ks = KeyStore.getInstance("AndroidKeyStore");
            ks.load(null);
            if (ks.containsAlias("plenty_data_lock")) ks.deleteEntry("plenty_data_lock");
        } catch (Exception e) {
            return false;
        }
        return true;
    }

    /** Opens what sealBytes made, or null. */
    public static byte[] openBytes(String alias, byte[] sealed) {
        if (sealed == null || sealed.length < 28) return null;
        try {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, key(alias), new GCMParameterSpec(128, sealed, 0, 12));
            return cipher.doFinal(sealed, 12, sealed.length - 12);
        } catch (Exception e) {
            return null;
        }
    }
}
