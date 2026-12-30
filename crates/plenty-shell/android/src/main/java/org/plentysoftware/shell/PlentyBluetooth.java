package org.plentysoftware.shell;

import android.bluetooth.BluetoothAdapter;
import android.bluetooth.BluetoothDevice;
import android.bluetooth.BluetoothManager;
import android.bluetooth.BluetoothServerSocket;
import android.bluetooth.BluetoothSocket;
import android.bluetooth.le.AdvertiseCallback;
import android.bluetooth.le.AdvertiseData;
import android.bluetooth.le.AdvertiseSettings;
import android.bluetooth.le.BluetoothLeAdvertiser;
import android.bluetooth.le.BluetoothLeScanner;
import android.bluetooth.le.ScanCallback;
import android.bluetooth.le.ScanFilter;
import android.bluetooth.le.ScanResult;
import android.bluetooth.le.ScanSettings;
import android.content.Context;
import android.os.Build;
import android.os.ParcelUuid;

import java.io.InputStream;
import java.io.OutputStream;
import java.util.Collections;
import java.util.UUID;

/**
 * Sending to a phone nearby over Bluetooth (Declan's answer P3; Android 10 and newer on both phones). Android no
 * longer tells an app its own Bluetooth address, so the waiting phone listens on a Bluetooth LE channel (L2CAP) and
 * announces it with a short token from its QR code; the sending phone looks for that token and connects. The bytes
 * are passed straight through to Rust, which encrypts them end to end and shows the 6-digit check as on Wi-Fi.
 * Needs Bluetooth on, and the Nearby devices permission (Android 12 and newer) or location (Android 10 and 11).
 */
public final class PlentyBluetooth {
    private PlentyBluetooth() {}

    /** Plenty's own service id for the announcement. */
    public static final UUID SERVICE = UUID.fromString("6c9e0d1a-3f42-4b7e-9a51-7d0e5c1b2a90");

    public static final int IDLE = 0;
    public static final int WAITING = 1;
    public static final int LOOKING = 2;
    public static final int CONNECTED = 3;
    public static final int FAILED = 4;

    private static volatile int state = IDLE;
    private static BluetoothServerSocket server;
    private static volatile BluetoothSocket socket;
    private static InputStream in;
    private static OutputStream out;
    private static AdvertiseCallback advertising;
    private static ScanCallback scanning;

    private static BluetoothAdapter adapter(Context c) {
        BluetoothManager bm = (BluetoothManager) c.getSystemService(Context.BLUETOOTH_SERVICE);
        return bm == null ? null : bm.getAdapter();
    }

    /** Whether Bluetooth is there and on, on Android 10 or newer. */
    public static boolean ready(Context c) {
        BluetoothAdapter a = adapter(c);
        return Build.VERSION.SDK_INT >= 29 && a != null && a.isEnabled();
    }

    public static int state() {
        return state;
    }

    /** Waits for the other phone: listens, and announces `token` (6 bytes from the QR code) with the channel. */
    @SuppressWarnings("MissingPermission")
    public static synchronized boolean listen(Context c, final byte[] token) {
        if (Build.VERSION.SDK_INT < 29) return false;
        if (!ready(c) || token == null || token.length != 6) return false;
        close();
        try {
            BluetoothAdapter a = adapter(c);
            server = a.listenUsingInsecureL2capChannel();
            int psm = server.getPsm();
            byte[] data = new byte[8];
            data[0] = (byte) (psm >> 8);
            data[1] = (byte) psm;
            System.arraycopy(token, 0, data, 2, 6);
            BluetoothLeAdvertiser adv = a.getBluetoothLeAdvertiser();
            if (adv == null) {
                close();
                return false;
            }
            advertising = new AdvertiseCallback() {
                @Override
                public void onStartFailure(int errorCode) {
                    state = FAILED;
                }
            };
            adv.startAdvertising(
                    new AdvertiseSettings.Builder()
                            .setAdvertiseMode(AdvertiseSettings.ADVERTISE_MODE_LOW_LATENCY)
                            .setConnectable(true)
                            .build(),
                    new AdvertiseData.Builder()
                            // service data alone (2 + 16 + 8 bytes) keeps the announcement within 31 bytes
                            .addServiceData(new ParcelUuid(SERVICE), data)
                            .build(),
                    advertising);
            state = WAITING;
            final BluetoothServerSocket s = server;
            new Thread(new Runnable() {
                @Override
                public void run() {
                    try {
                        BluetoothSocket got = s.accept();
                        opened(got);
                    } catch (Exception e) {
                        if (state == WAITING) state = FAILED;
                    }
                }
            }, "plenty-bluetooth-listen").start();
            return true;
        } catch (Exception e) {
            close();
            state = FAILED;
            return false;
        }
    }

    /** Looks for the phone announcing `token` and connects to it. */
    @SuppressWarnings("MissingPermission")
    public static synchronized boolean connect(Context c, final byte[] token) {
        if (!ready(c) || token == null || token.length != 6) return false;
        close();
        final BluetoothAdapter a = adapter(c);
        final BluetoothLeScanner sc = a.getBluetoothLeScanner();
        if (sc == null) return false;
        scanning = new ScanCallback() {
            @Override
            public void onScanResult(int type, ScanResult r) {
                if (r.getScanRecord() == null) return;
                byte[] d = r.getScanRecord().getServiceData(new ParcelUuid(SERVICE));
                if (d == null || d.length != 8) return;
                for (int i = 0; i < 6; i++) if (d[2 + i] != token[i]) return;
                final int psm = ((d[0] & 0xff) << 8) | (d[1] & 0xff);
                final BluetoothDevice dev = r.getDevice();
                synchronized (PlentyBluetooth.class) {
                    if (state != LOOKING) return;
                    state = WAITING;
                    try {
                        sc.stopScan(this);
                    } catch (RuntimeException e) {
                        // already stopped
                    }
                }
                new Thread(new Runnable() {
                    @Override
                    public void run() {
                        if (Build.VERSION.SDK_INT < 29) return;
                        try {
                            BluetoothSocket s = dev.createInsecureL2capChannel(psm);
                            s.connect();
                            opened(s);
                        } catch (Exception e) {
                            state = FAILED;
                        }
                    }
                }, "plenty-bluetooth-connect").start();
            }

            @Override
            public void onScanFailed(int errorCode) {
                state = FAILED;
            }
        };
        try {
            state = LOOKING;
            sc.startScan(
                    Collections.singletonList(new ScanFilter.Builder().setServiceData(new ParcelUuid(SERVICE), new byte[0]).build()),
                    new ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).build(),
                    scanning);
            return true;
        } catch (RuntimeException e) {
            state = FAILED;
            return false;
        }
    }

    private static synchronized void opened(BluetoothSocket s) throws java.io.IOException {
        socket = s;
        in = s.getInputStream();
        out = s.getOutputStream();
        state = CONNECTED;
    }

    /** Up to `max` bytes from the other phone (blocks until some come); an empty array at the end, null on a problem. */
    public static byte[] read(int max) {
        InputStream i = in;
        if (i == null) return null;
        try {
            byte[] buf = new byte[Math.max(1, Math.min(max, 64 * 1024))];
            int n = i.read(buf);
            if (n < 0) return new byte[0];
            byte[] got = new byte[n];
            System.arraycopy(buf, 0, got, 0, n);
            return got;
        } catch (Exception e) {
            return null;
        }
    }

    /** Sends bytes to the other phone. False on a problem. */
    public static boolean write(byte[] data) {
        OutputStream o = out;
        if (o == null || data == null) return false;
        try {
            o.write(data);
            o.flush();
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** Stops listening, looking and any connection. */
    @SuppressWarnings("MissingPermission")
    public static synchronized void stop(Context c) {
        BluetoothAdapter a = adapter(c);
        if (a != null) {
            try {
                if (advertising != null && a.getBluetoothLeAdvertiser() != null) a.getBluetoothLeAdvertiser().stopAdvertising(advertising);
                if (scanning != null && a.getBluetoothLeScanner() != null) a.getBluetoothLeScanner().stopScan(scanning);
            } catch (RuntimeException e) {
                // Bluetooth went off: nothing to stop
            }
        }
        advertising = null;
        scanning = null;
        close();
        state = IDLE;
    }

    private static synchronized void close() {
        try {
            if (server != null) server.close();
        } catch (Exception e) {
            // already closed
        }
        try {
            if (socket != null) socket.close();
        } catch (Exception e) {
            // already closed
        }
        server = null;
        socket = null;
        in = null;
        out = null;
    }
}
