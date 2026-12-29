package org.plentysoftware.shell;

import android.content.Context;
import android.net.nsd.NsdManager;
import android.net.nsd.NsdServiceInfo;
import android.net.wifi.WifiManager;

import java.net.InetAddress;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/**
 * Android's network service discovery for Other ways to sync (the Kotlin PhoneSync's advertise and look): a round
 * listens under names only the pair knows, and looks for the paired phones' names. The names come from Rust
 * (plenty_crypto::pairing::discovery_name); no logic here beyond Android's calls (docs/SHELL.md "Nearby").
 */
public final class PlentyNsd {
    private PlentyNsd() {}

    private static final String TYPE = "_plentysync._tcp.";
    private static final Map<Integer, List<NsdManager.RegistrationListener>> ADVERTISED = new HashMap<>();
    private static final Map<Integer, WifiManager.MulticastLock> LOCKS = new HashMap<>();
    private static int next = 1;

    /** Listens under each name on the port, until stop(handle). 0 when Android has no discovery. */
    public static synchronized int advertise(Context c, String[] names, int port) {
        NsdManager nsd = (NsdManager) c.getApplicationContext().getSystemService(Context.NSD_SERVICE);
        if (nsd == null) return 0;
        int handle = next++;
        try {
            WifiManager wifi = (WifiManager) c.getApplicationContext().getSystemService(Context.WIFI_SERVICE);
            if (wifi != null) {
                WifiManager.MulticastLock lock = wifi.createMulticastLock("plenty-sync");
                lock.setReferenceCounted(false);
                lock.acquire();
                LOCKS.put(handle, lock);
            }
        } catch (Exception ignored) {
        }
        List<NsdManager.RegistrationListener> list = new ArrayList<>();
        for (String name : names) {
            NsdManager.RegistrationListener l = new NsdManager.RegistrationListener() {
                @Override public void onRegistrationFailed(NsdServiceInfo i, int code) {}
                @Override public void onUnregistrationFailed(NsdServiceInfo i, int code) {}
                @Override public void onServiceRegistered(NsdServiceInfo i) {}
                @Override public void onServiceUnregistered(NsdServiceInfo i) {}
            };
            try {
                NsdServiceInfo info = new NsdServiceInfo();
                info.setServiceName(name);
                info.setServiceType(TYPE);
                info.setPort(port);
                nsd.registerService(info, NsdManager.PROTOCOL_DNS_SD, l);
                list.add(l);
            } catch (Exception ignored) {
            }
        }
        ADVERTISED.put(handle, list);
        return handle;
    }

    /** Stops listening under the names. */
    public static synchronized void stop(Context c, int handle) {
        NsdManager nsd = (NsdManager) c.getApplicationContext().getSystemService(Context.NSD_SERVICE);
        List<NsdManager.RegistrationListener> list = ADVERTISED.remove(handle);
        if (nsd != null && list != null) {
            for (NsdManager.RegistrationListener l : list) {
                try {
                    nsd.unregisterService(l);
                } catch (Exception ignored) {
                }
            }
        }
        WifiManager.MulticastLock lock = LOCKS.remove(handle);
        if (lock != null) {
            try {
                lock.release();
            } catch (Exception ignored) {
            }
        }
    }

    /**
     * Holds the Wi-Fi's multicast lock until releaseMulticast(handle), so mDNS answers reach this app while it looks
     * (Plenty Core 0.35.1: plenty-cast finding TVs). 0 when the phone has no Wi-Fi manager or refused.
     */
    public static synchronized int holdMulticast(Context c, String tag) {
        try {
            WifiManager wifi = (WifiManager) c.getApplicationContext().getSystemService(Context.WIFI_SERVICE);
            if (wifi == null) return 0;
            WifiManager.MulticastLock lock = wifi.createMulticastLock(tag);
            lock.setReferenceCounted(false);
            lock.acquire();
            int handle = next++;
            LOCKS.put(handle, lock);
            return handle;
        } catch (Exception e) {
            return 0;
        }
    }

    /** Lets go of a lock holdMulticast gave. */
    public static synchronized void releaseMulticast(int handle) {
        WifiManager.MulticastLock lock = LOCKS.remove(handle);
        if (lock != null) {
            try {
                lock.release();
            } catch (Exception ignored) {
            }
        }
    }

    /** Looks for the names for up to ms: each found as "name\nhost\nport". */
    @SuppressWarnings("deprecation")
    public static String[] look(Context c, String[] names, long ms) {
        NsdManager nsd = (NsdManager) c.getApplicationContext().getSystemService(Context.NSD_SERVICE);
        if (nsd == null || names.length == 0) return new String[0];
        final Set<String> wanted = new HashSet<>();
        for (String n : names) wanted.add(n);
        final List<NsdServiceInfo> seen = new ArrayList<>();
        final CountDownLatch failed = new CountDownLatch(1);
        NsdManager.DiscoveryListener d = new NsdManager.DiscoveryListener() {
            @Override public void onStartDiscoveryFailed(String t, int code) { failed.countDown(); }
            @Override public void onStopDiscoveryFailed(String t, int code) {}
            @Override public void onDiscoveryStarted(String t) {}
            @Override public void onDiscoveryStopped(String t) {}
            @Override public void onServiceLost(NsdServiceInfo i) {}
            @Override public void onServiceFound(NsdServiceInfo i) {
                if (i != null && wanted.contains(i.getServiceName())) {
                    synchronized (seen) {
                        seen.add(i);
                    }
                }
            }
        };
        try {
            nsd.discoverServices(TYPE, NsdManager.PROTOCOL_DNS_SD, d);
        } catch (Exception e) {
            return new String[0];
        }
        try {
            failed.await(ms, TimeUnit.MILLISECONDS);
        } catch (InterruptedException ignored) {
        } finally {
            try {
                nsd.stopServiceDiscovery(d);
            } catch (Exception ignored) {
            }
        }
        List<NsdServiceInfo> found;
        synchronized (seen) {
            found = new ArrayList<>(seen);
        }
        List<String> out = new ArrayList<>();
        Set<String> done = new HashSet<>();
        // resolved one at a time (older Android refuses two at once)
        for (NsdServiceInfo info : found) {
            if (!done.add(info.getServiceName())) continue;
            final CountDownLatch latch = new CountDownLatch(1);
            final String[] where = new String[2];
            try {
                nsd.resolveService(info, new NsdManager.ResolveListener() {
                    @Override public void onResolveFailed(NsdServiceInfo i, int code) { latch.countDown(); }
                    @Override public void onServiceResolved(NsdServiceInfo i) {
                        InetAddress h = i == null ? null : i.getHost();
                        if (h != null && i.getPort() > 0 && i.getPort() < 65536) {
                            where[0] = h.getHostAddress();
                            where[1] = Integer.toString(i.getPort());
                        }
                        latch.countDown();
                    }
                });
                latch.await(3, TimeUnit.SECONDS);
            } catch (Exception ignored) {
            }
            if (where[0] != null) out.add(info.getServiceName() + "\n" + where[0] + "\n" + where[1]);
        }
        return out.toArray(new String[0]);
    }
}
