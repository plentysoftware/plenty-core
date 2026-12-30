package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.content.Context;
import android.os.BatteryManager;
import android.net.ConnectivityManager;
import android.net.NetworkCapabilities;

/**
 * The phone's connection for choosing a server's address (Plenty Core 0.34.9, plenty_sync::addresses): Wi-Fi or
 * Ethernet tries the home address first, mobile data only the away one. Read by Rust on each call
 * (plenty_shell::screen::network_kind). Needs ACCESS_NETWORK_STATE. No other logic here.
 */
public final class PlentyNetwork {
    private PlentyNetwork() {}

    /** 1 Wi-Fi or Ethernet, 2 mobile data, 0 neither or not known. */
    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    public static int kind(Context c) {
        if (c.checkSelfPermission(android.Manifest.permission.ACCESS_NETWORK_STATE) != android.content.pm.PackageManager.PERMISSION_GRANTED) return 0;
        try {
            ConnectivityManager cm = c.getSystemService(ConnectivityManager.class);
            if (cm == null) return 0;
            NetworkCapabilities caps = cm.getNetworkCapabilities(cm.getActiveNetwork());
            if (caps == null) return 0;
            if (caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)
                || caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)) return 1;
            if (caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR)) return 2;
            return 0;
        } catch (Throwable t) {
            return 0;
        }
    }

    /** Whether the phone is charging now (Plenty Core 0.35.0: sync's Only while charging). */
    public static boolean charging(Context c) {
        try {
            BatteryManager b = c.getSystemService(BatteryManager.class);
            return b != null && b.isCharging();
        } catch (Throwable t) {
            return false;
        }
    }
}
