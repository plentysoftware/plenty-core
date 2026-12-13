package org.plentysoftware.shell;

import android.app.Activity;
import android.content.DialogInterface;
import android.hardware.biometrics.BiometricPrompt;
import android.os.Build;
import android.os.CancellationSignal;

import java.util.concurrent.Executor;

/**
 * App lock's fingerprint: Android's own BiometricPrompt (Android 9 and newer), shown on the screen's thread. The
 * answer goes back to Rust once: 1 recognised, 0 cancelled or refused, -1 none set up or not on this phone. No logic.
 */
public final class PlentyBiometric {
    private PlentyBiometric() {}

    private static native void answered(int request, int answer);

    public static void ask(final Activity a, final int request, final String title, final String cancel) {
        if (Build.VERSION.SDK_INT < 28) {
            answered(request, -1);
            return;
        }
        a.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    Executor ui = a.getMainExecutor();
                    BiometricPrompt prompt = new BiometricPrompt.Builder(a)
                            .setTitle(title)
                            .setNegativeButton(cancel, ui, new DialogInterface.OnClickListener() {
                                @Override
                                public void onClick(DialogInterface d, int which) {
                                    answered(request, 0);
                                }
                            })
                            .build();
                    prompt.authenticate(new CancellationSignal(), ui, new BiometricPrompt.AuthenticationCallback() {
                        @Override
                        public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult r) {
                            answered(request, 1);
                        }

                        @Override
                        public void onAuthenticationError(int code, CharSequence words) {
                            boolean none = code == BiometricPrompt.BIOMETRIC_ERROR_NO_BIOMETRICS
                                    || code == BiometricPrompt.BIOMETRIC_ERROR_HW_NOT_PRESENT
                                    || code == BiometricPrompt.BIOMETRIC_ERROR_HW_UNAVAILABLE;
                            // 13: the Cancel button, already answered by its listener
                            if (code != 13) answered(request, none ? -1 : 0);
                        }
                    });
                } catch (Exception e) {
                    answered(request, -1);
                }
            }
        });
    }
}
