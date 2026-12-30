package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.app.Activity;
import android.app.KeyguardManager;
import android.content.DialogInterface;
import android.hardware.biometrics.BiometricPrompt;
import android.os.Build;
import android.os.CancellationSignal;
import android.util.Log;

import java.util.concurrent.Executor;

/**
 * App lock's fingerprint: Android's own BiometricPrompt (Android 9 and newer), shown on the screen's thread. The
 * answer goes back to Rust once: 1 recognised, 0 cancelled or refused, -1 none set up or not on this phone. And
 * unlocking one thing (Wallet's ID cards): the same prompt allowing the phone's PIN, pattern or password too
 * (Android 10 and newer; older ones go through PlentyPick's confirm-credential screen). No logic.
 */
public final class PlentyBiometric {
    private PlentyBiometric() {}

    private static final String TAG = "PlentyBiometric";

    /**
     * The app's Rust library is loaded by NativeActivity outside the class loader's list, so the answer's native
     * method (found by name) isn't seen from here until the class loader loads it too, as every other class here
     * does (Plenty Core 0.34.6: the answer never reached Rust, UnsatisfiedLinkError, Talk on the Pixel 3a).
     */
    private static void loadRust(Activity a) {
        try {
            PlentyRust.load(a);
        } catch (Throwable e) {
            Log.w(TAG, "the Rust library didn't load", e);
        }
    }

    private static native void answered(int request, int answer);

    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    public static void ask(final Activity a, final int request, final String title, final String cancel) {
        loadRust(a);
        if (a.checkSelfPermission(android.Manifest.permission.USE_BIOMETRIC) != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            answered(request, -1);
            return;
        }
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

    /** Whether the phone has a screen lock (a PIN, pattern or password), which unlocking one thing needs. */
    public static boolean hasLock(Activity a) {
        KeyguardManager km = a.getSystemService(KeyguardManager.class);
        return km != null && km.isDeviceSecure();
    }

    /**
     * Unlocks one thing with a fingerprint, face or the phone's PIN (Android 10 and newer): 1 unlocked, 0 cancelled,
     * -1 no screen lock on this phone.
     */
    @SuppressWarnings("deprecation")
    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    public static void unlock(final Activity a, final int request, final String title, final String subtitle) {
        loadRust(a);
        if (a.checkSelfPermission(android.Manifest.permission.USE_BIOMETRIC) != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            answered(request, -1);
            return;
        }
        if (Build.VERSION.SDK_INT < 29 || !hasLock(a)) {
            answered(request, -1);
            return;
        }
        a.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    Executor ui = a.getMainExecutor();
                    BiometricPrompt.Builder b = new BiometricPrompt.Builder(a).setTitle(title);
                    if (subtitle != null && !subtitle.isEmpty()) b.setSubtitle(subtitle);
                    if (Build.VERSION.SDK_INT >= 30) {
                        b.setAllowedAuthenticators(android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_WEAK
                                | android.hardware.biometrics.BiometricManager.Authenticators.DEVICE_CREDENTIAL);
                    } else {
                        b.setDeviceCredentialAllowed(true);
                    }
                    b.build().authenticate(new CancellationSignal(), ui, new BiometricPrompt.AuthenticationCallback() {
                        @Override
                        public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult r) {
                            answered(request, 1);
                        }

                        @Override
                        public void onAuthenticationError(int code, CharSequence words) {
                            // 14: no PIN, pattern or password set
                            answered(request, code == 14 ? -1 : 0);
                        }
                    });
                } catch (Exception e) {
                    answered(request, 0);
                }
            }
        });
    }
}
