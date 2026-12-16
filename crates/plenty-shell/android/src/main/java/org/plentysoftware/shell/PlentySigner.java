package org.plentysoftware.shell;

import android.content.Context;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.os.Build;

/**
 * The certificates this app is signed with, as SHA-256 digests in hex, for Is this app genuine?
 * (plenty_shell::signer, plenty_privacy::genuine decides). Never throws: an empty list when Android won't say.
 */
public final class PlentySigner {
    private PlentySigner() {}

    @SuppressWarnings("deprecation")
    public static String[] digests(Context c) {
        try {
            PackageManager pm = c.getPackageManager();
            Signature[] sigs;
            if (Build.VERSION.SDK_INT >= 28) {
                PackageInfo pi = pm.getPackageInfo(c.getPackageName(), PackageManager.GET_SIGNING_CERTIFICATES);
                if (pi.signingInfo == null) return new String[0];
                sigs = pi.signingInfo.hasMultipleSigners()
                        ? pi.signingInfo.getApkContentsSigners()
                        : pi.signingInfo.getSigningCertificateHistory();
                // with a rotated key the history runs oldest first: the one signing now is the last
                if (!pi.signingInfo.hasMultipleSigners() && sigs != null && sigs.length > 1) {
                    sigs = new Signature[] {sigs[sigs.length - 1]};
                }
            } else {
                sigs = pm.getPackageInfo(c.getPackageName(), PackageManager.GET_SIGNATURES).signatures;
            }
            if (sigs == null) return new String[0];
            String[] out = new String[sigs.length];
            java.security.MessageDigest md = java.security.MessageDigest.getInstance("SHA-256");
            for (int i = 0; i < sigs.length; i++) {
                byte[] d = md.digest(sigs[i].toByteArray());
                StringBuilder sb = new StringBuilder();
                for (byte b : d) sb.append(String.format("%02x", b & 0xff));
                out[i] = sb.toString();
            }
            return out;
        } catch (Throwable t) {
            return new String[0];
        }
    }
}
