package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.content.Context;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;

/**
 * A private Wi-Fi link (Declan's answer P3): Android's local-only hotspot, with no internet, so the phone's mobile
 * data keeps working for everything else. Rust starts it, polls {@link #state()}, puts its name and password in a
 * QR code (plenty_sync::ways::HotspotCode), and stops it when the send is done. Needs Wi-Fi on, and the Nearby
 * devices permission (Android 13 and newer) or location (Android 8 to 12), asked by Rust only the first time.
 */
public final class PlentyHotspot {
    private PlentyHotspot() {}

    /** Not started. */
    public static final int IDLE = 0;
    /** Asked for; Android hasn't answered yet. */
    public static final int STARTING = 1;
    /** Up: {@link #name()} and {@link #password()} hold its details. */
    public static final int ON = 2;
    /** Android said no: {@link #reason()} says why. */
    public static final int FAILED = 3;
    /** Android closed it (another hotspot started, or Wi-Fi went off). */
    public static final int STOPPED = 4;

    private static volatile int state = IDLE;
    private static volatile int reason;
    private static volatile String name;
    private static volatile String password;
    private static WifiManager.LocalOnlyHotspotReservation reservation;

    /** Starts the link. False when this phone can't (before Android 8, or no Wi-Fi). */
    @SuppressWarnings("deprecation")
    public static synchronized boolean start(Context c) {
        if (Build.VERSION.SDK_INT >= 33
            ? c.checkSelfPermission(android.Manifest.permission.NEARBY_WIFI_DEVICES) != android.content.pm.PackageManager.PERMISSION_GRANTED
            : c.checkSelfPermission(android.Manifest.permission.ACCESS_FINE_LOCATION) != android.content.pm.PackageManager.PERMISSION_GRANTED) return false;
        WifiManager wm = (WifiManager) c.getApplicationContext().getSystemService(Context.WIFI_SERVICE);
        if (wm == null) return false;
        stop();
        state = STARTING;
        try {
            wm.startLocalOnlyHotspot(new WifiManager.LocalOnlyHotspotCallback() {
                @Override
                public void onStarted(WifiManager.LocalOnlyHotspotReservation r) {
                    synchronized (PlentyHotspot.class) {
                        reservation = r;
                        String n = null;
                        String p = null;
                        if (Build.VERSION.SDK_INT >= 30) {
                            android.net.wifi.SoftApConfiguration conf = r.getSoftApConfiguration();
                            n = Build.VERSION.SDK_INT >= 33 && conf.getWifiSsid() != null
                                    ? conf.getWifiSsid().toString() : conf.getSsid();
                            p = conf.getPassphrase();
                        } else if (r.getWifiConfiguration() != null) {
                            n = r.getWifiConfiguration().SSID;
                            p = r.getWifiConfiguration().preSharedKey;
                        }
                        name = unquote(n);
                        password = unquote(p);
                        state = ON;
                    }
                }

                @Override
                public void onStopped() {
                    state = STOPPED;
                }

                @Override
                public void onFailed(int why) {
                    reason = why;
                    state = FAILED;
                }
            }, new Handler(Looper.getMainLooper()));
            return true;
        } catch (RuntimeException e) {
            // a permission missing, or the phone's own hotspot is on
            reason = -1;
            state = FAILED;
            return false;
        }
    }

    private static String unquote(String s) {
        if (s != null && s.length() >= 2 && s.startsWith("\"") && s.endsWith("\"")) return s.substring(1, s.length() - 1);
        return s;
    }

    public static int state() {
        return state;
    }

    /**
     * Why it failed: Android's LocalOnlyHotspotCallback reasons (1 no channel, 2 generic, 3 incompatible mode: the
     * phone's own hotspot is on, 4 tethering not allowed), or -1 when Android refused the ask.
     */
    public static int reason() {
        return reason;
    }

    public static String name() {
        return name;
    }

    public static String password() {
        return password;
    }

    /** Stops the link (when the send is done, or the screen closes). */
    public static synchronized void stop() {
        if (reservation != null) {
            try {
                reservation.close();
            } catch (RuntimeException e) {
                // already gone
            }
        }
        reservation = null;
        name = null;
        password = null;
        if (state != FAILED) state = IDLE;
    }
}
