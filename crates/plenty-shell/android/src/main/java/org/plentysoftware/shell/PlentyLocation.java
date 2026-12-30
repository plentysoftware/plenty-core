package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.content.Context;
import android.location.Location;
import android.location.LocationListener;
import android.location.LocationManager;
import android.os.Build;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.HandlerThread;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

/**
 * Rough location, once, while the app is open (docs/SHELL.md "Location"): Android's own LocationManager, never
 * Google's services. Hands Rust lines of "source,lat,lon,accuracy,time"; Rust chooses. No logic here beyond
 * Android's calls, and nothing is logged.
 */
public final class PlentyLocation {
    private PlentyLocation() {}

    private static LocationManager manager(Context c) {
        return (LocationManager) c.getSystemService(Context.LOCATION_SERVICE);
    }

    private static String line(String source, Location l) {
        return source + "," + l.getLatitude() + "," + l.getLongitude() + "," + l.getAccuracy() + "," + l.getTime();
    }

    /** Whether location is on in the phone's settings. */
    public static boolean on(Context c) {
        LocationManager m = manager(c);
        if (m == null) return false;
        if (Build.VERSION.SDK_INT >= 28) return m.isLocationEnabled();
        for (String p : m.getProviders(true)) if (!LocationManager.PASSIVE_PROVIDER.equals(p)) return true;
        return false;
    }

    /** Every position the phone already has, one per source. */
    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    public static String[] last(Context c) {
        if (c.checkSelfPermission(android.Manifest.permission.ACCESS_FINE_LOCATION) != android.content.pm.PackageManager.PERMISSION_GRANTED
            && c.checkSelfPermission(android.Manifest.permission.ACCESS_COARSE_LOCATION) != android.content.pm.PackageManager.PERMISSION_GRANTED) return new String[0];
        LocationManager m = manager(c);
        if (m == null) return new String[0];
        List<String> out = new ArrayList<>();
        for (String p : m.getProviders(true)) {
            try {
                Location l = m.getLastKnownLocation(p);
                if (l != null) out.add(line(p, l));
            } catch (SecurityException | IllegalArgumentException e) {
                // not allowed, or the source went away: skip it
            }
        }
        return out.toArray(new String[0]);
    }

    /**
     * Asks every source at once; the first answer, or nothing after `waitMs`. Blocks the calling thread. On a phone
     * without Google's location service (GrapheneOS, CalyxOS with network location off) GPS is the only source, and a
     * first fix indoors can take a minute: plenty_shell::location::fix_now waits up to 60 seconds.
     */
    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    public static String[] current(Context c, long waitMs) {
        if (c.checkSelfPermission(android.Manifest.permission.ACCESS_FINE_LOCATION) != android.content.pm.PackageManager.PERMISSION_GRANTED
            && c.checkSelfPermission(android.Manifest.permission.ACCESS_COARSE_LOCATION) != android.content.pm.PackageManager.PERMISSION_GRANTED) return new String[0];
        LocationManager m = manager(c);
        if (m == null) return new String[0];
        List<String> sources = new ArrayList<>();
        for (String p : m.getProviders(true)) if (!LocationManager.PASSIVE_PROVIDER.equals(p)) sources.add(p);
        if (sources.isEmpty()) return new String[0];
        CountDownLatch done = new CountDownLatch(1);
        AtomicReference<String> first = new AtomicReference<>();
        CancellationSignal cancel = new CancellationSignal();
        List<LocationListener> listeners = new ArrayList<>();
        HandlerThread thread = null;
        ExecutorService run = null;
        try {
            if (Build.VERSION.SDK_INT >= 30) {
                run = Executors.newSingleThreadExecutor();
                for (String p : sources) {
                    // each source on its own: one that refuses (GPS with rough location only, on an older phone)
                    // never stops the others (Plenty Core 0.34.0, WX-09)
                    try {
                        m.getCurrentLocation(p, cancel, run, l -> {
                            if (l != null && first.compareAndSet(null, line(p, l))) done.countDown();
                        });
                    } catch (SecurityException | IllegalArgumentException e) {
                        // not allowed for this source, or it went away: the others still answer
                    }
                }
            } else {
                thread = new HandlerThread("plenty-location");
                thread.start();
                for (String p : sources) {
                    LocationListener listener = new LocationListener() {
                        @Override public void onLocationChanged(Location l) {
                            if (l != null && first.compareAndSet(null, line(p, l))) done.countDown();
                        }
                        @Override public void onStatusChanged(String s, int i, Bundle b) {}
                        @Override public void onProviderEnabled(String s) {}
                        @Override public void onProviderDisabled(String s) {}
                    };
                    try {
                        m.requestSingleUpdate(p, listener, thread.getLooper());
                        listeners.add(listener);
                    } catch (SecurityException | IllegalArgumentException e) {
                        // not allowed for this source, or it went away: the others still answer
                    }
                }
            }
            done.await(Math.max(1000, waitMs), TimeUnit.MILLISECONDS);
        } catch (SecurityException | IllegalArgumentException | InterruptedException e) {
            // not allowed, a source went away, or the wait was cut short: whatever came, came
        } finally {
            cancel.cancel();
            for (LocationListener l : listeners) {
                try { m.removeUpdates(l); } catch (RuntimeException e) { /* already gone */ }
            }
            if (thread != null) thread.quitSafely();
            if (run != null) run.shutdown();
        }
        String got = first.get();
        return got == null ? new String[0] : new String[] { got };
    }
}
