package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import androidx.annotation.ChecksSdkIntAtLeast;

import android.content.Context;
import android.net.ConnectivityManager;
import android.net.LinkProperties;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.NetworkRequest;
import android.net.RouteInfo;
import android.net.wifi.WifiNetworkSpecifier;
import android.os.Build;

/**
 * Joining another phone's private Wi-Fi link from its QR code (Declan's answer P3; Android 10 and newer, where
 * Android asks the person once with its own dialog and no typing). The app's own connections go over the link while
 * it's joined ({@link #joined}), so the send reaches the other phone; everything else on the phone stays on its
 * usual network. Rust polls {@link #state()} and calls {@link #leave} when done.
 */
public final class PlentyWifiJoin {
    private PlentyWifiJoin() {}

    public static final int IDLE = 0;
    /** Android is asking the person, or joining. */
    public static final int JOINING = 1;
    /** Joined: {@link #gateway()} is the other phone's address on the link. */
    public static final int JOINED = 2;
    /** The person said no, or the link couldn't be found. */
    public static final int FAILED = 3;
    /** The link went away. */
    public static final int LOST = 4;

    private static volatile int state = IDLE;
    private static volatile String gateway;
    private static ConnectivityManager.NetworkCallback callback;

    /** Whether this phone can join without typing (Android 10 and newer). */
    @ChecksSdkIntAtLeast(api = 29)
    public static boolean canJoin() {
        return Build.VERSION.SDK_INT >= 29;
    }

    /** Starts joining the link named `name` with `password` (WPA2). False when this phone can't. */
    public static synchronized boolean join(Context c, String name, String password) {
        if (Build.VERSION.SDK_INT < 29) return false;
        leave(c);
        final ConnectivityManager cm = (ConnectivityManager) c.getApplicationContext().getSystemService(Context.CONNECTIVITY_SERVICE);
        if (cm == null) return false;
        try {
            WifiNetworkSpecifier spec = new WifiNetworkSpecifier.Builder()
                    .setSsid(name)
                    .setWpa2Passphrase(password)
                    .build();
            NetworkRequest req = new NetworkRequest.Builder()
                    .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
                    .removeCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                    .setNetworkSpecifier(spec)
                    .build();
            state = JOINING;
            callback = new ConnectivityManager.NetworkCallback() {
                @Override
                // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
                @SuppressLint("MissingPermission")
                public void onAvailable(Network n) {
                    // the app's own connections use the link while joined
                    cm.bindProcessToNetwork(n);
                    gateway = gatewayOf(c.checkSelfPermission(android.Manifest.permission.ACCESS_NETWORK_STATE) == android.content.pm.PackageManager.PERMISSION_GRANTED ? cm.getLinkProperties(n) : null);
                    state = JOINED;
                }

                @Override
                public void onUnavailable() {
                    state = FAILED;
                }

                @Override
                public void onLost(Network n) {
                    cm.bindProcessToNetwork(null);
                    state = LOST;
                }
            };
            cm.requestNetwork(req, callback);
            return true;
        } catch (RuntimeException e) {
            state = FAILED;
            return false;
        }
    }

    private static String gatewayOf(LinkProperties lp) {
        if (lp == null) return null;
        if (Build.VERSION.SDK_INT >= 30 && lp.getDhcpServerAddress() != null) {
            return lp.getDhcpServerAddress().getHostAddress();
        }
        for (RouteInfo r : lp.getRoutes()) {
            if (r.getGateway() != null && r.getGateway() instanceof java.net.Inet4Address
                    && !r.getGateway().isAnyLocalAddress()) {
                return r.getGateway().getHostAddress();
            }
        }
        return null;
    }

    public static int state() {
        return state;
    }

    /** The other phone's address on the link, once joined. */
    public static String gateway() {
        return gateway;
    }

    /** Leaves the link: the app's connections go back to the phone's usual network. */
    public static synchronized void leave(Context c) {
        ConnectivityManager cm = (ConnectivityManager) c.getApplicationContext().getSystemService(Context.CONNECTIVITY_SERVICE);
        if (cm != null) {
            cm.bindProcessToNetwork(null);
            if (callback != null) {
                try {
                    cm.unregisterNetworkCallback(callback);
                } catch (RuntimeException e) {
                    // already gone
                }
            }
        }
        callback = null;
        gateway = null;
        state = IDLE;
    }
}
