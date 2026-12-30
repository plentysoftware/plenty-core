package org.plentysoftware.shell;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.hardware.TriggerEvent;
import android.hardware.TriggerEventListener;
import android.location.Location;
import android.location.LocationListener;
import android.location.LocationManager;
import android.net.Uri;
import android.os.BatteryManager;
import android.os.Build;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.provider.Settings;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Locale;
import java.util.concurrent.ConcurrentLinkedQueue;

/**
 * Location all the time (docs/SHELL.md "Tracking"; plenty_shell::tracking): a foreground service of type location
 * that listens to exactly what Rust asks for (GPS and network at a rate, the passive provider, the significant-motion
 * one-shot, the accelerometer while driving, proximity alerts around places) and keeps what it hears as lines Rust
 * takes. Android's own LocationManager, never Google's services. When Android starts it again by itself, or after a
 * restart (Boot), it loads the app's Rust and hands the app's background hook the job "plenty-tracking". No logic
 * here; positions never go in the log.
 */
public class PlentyTracking extends Service implements LocationListener, SensorEventListener {
    static final String TAG = "PlentyTracking";
    static final int NOTE = 0x504c54;
    static final String PREFS = "plenty_tracking";
    static final String NEAR = "org.plentysoftware.shell.NEAR";
    static final String ACTION = "org.plentysoftware.shell.TRACKING_ACTION";
    /** Android 10's location type (ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION). */
    static final int LOCATION_TYPE = 8;
    static final int MOST = 20000;

    private static final ConcurrentLinkedQueue<String> HEARD = new ConcurrentLinkedQueue<>();
    private static volatile PlentyTracking running;
    private static volatile boolean rustStarted;

    private final ArrayList<String> nearIds = new ArrayList<>();
    private TriggerEventListener motion;
    private boolean accelOn;
    private final float[] gravity = new float[3];
    private final StringBuilder accel = new StringBuilder();
    private long accelStart;
    private int accelCount;

    static native boolean started(Context c);

    static void add(String line) {
        if (HEARD.size() < MOST) HEARD.add(line);
    }

    // ---------------------------------------------------------------- from Rust

    public static void start(Context c, String json) {
        c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString("ask", json).putBoolean("on", true).apply();
        PlentyTracking s = running;
        if (s != null) {
            s.apply();
            return;
        }
        Intent i = new Intent().setComponent(PlentyParts.find(c, PlentyTracking.class, PlentyParts.SERVICE));
        try {
            c.startForegroundService(i);
        } catch (Throwable t) {
            Log.w(TAG, "sharing couldn't start", t);
        }
    }

    public static void stop(Context c) {
        c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean("on", false).apply();
        try {
            c.stopService(new Intent().setComponent(PlentyParts.find(c, PlentyTracking.class, PlentyParts.SERVICE)));
        } catch (Throwable t) {
            Log.w(TAG, "sharing couldn't stop", t);
        }
    }

    public static boolean isOn(Context c) {
        return c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean("on", false);
    }

    public static boolean allTheTime(Context c) {
        if (Build.VERSION.SDK_INT < 29) {
            return c.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED
                || c.checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED;
        }
        return c.checkSelfPermission(Manifest.permission.ACCESS_BACKGROUND_LOCATION) == PackageManager.PERMISSION_GRANTED;
    }

    public static boolean batteryOk(Context c) {
        PowerManager pm = c.getSystemService(PowerManager.class);
        return pm != null && pm.isIgnoringBatteryOptimizations(c.getPackageName());
    }

    @SuppressLint("BatteryLife")
    public static void askBattery(Context c) {
        Intent i = new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:" + c.getPackageName()))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        try {
            c.startActivity(i);
        } catch (Throwable t) {
            try {
                c.startActivity(new Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } catch (Throwable ignored) {
                // nothing to open
            }
        }
    }

    public static void openAppPage(Context c) {
        try {
            c.startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + c.getPackageName()))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } catch (Throwable ignored) {
            // nothing to open
        }
    }

    /** Percent, plus 1000 while charging; -1 unknown. */
    public static int battery(Context c) {
        Intent b = c.registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        if (b == null) return -1;
        int level = b.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
        int scale = b.getIntExtra(BatteryManager.EXTRA_SCALE, 100);
        if (level < 0 || scale <= 0) return -1;
        int status = b.getIntExtra(BatteryManager.EXTRA_STATUS, -1);
        boolean charging = status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL;
        return level * 100 / scale + (charging ? 1000 : 0);
    }

    public static String[] take(Context c) {
        ArrayList<String> out = new ArrayList<>();
        String s;
        while ((s = HEARD.poll()) != null) out.add(s);
        PlentyTracking t = running;
        if (t != null) t.flushAccel();
        while ((s = HEARD.poll()) != null) out.add(s);
        return out.toArray(new String[0]);
    }

    /** After a restart or an update: sharing carries on if it was on. */
    public static class Boot extends BroadcastReceiver {
        @Override
        public void onReceive(Context c, Intent intent) {
            if (!isOn(c)) return;
            start(c, c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString("ask", "{}"));
        }
    }

    /** Proximity alerts and the notification's button. */
    public static class Near extends BroadcastReceiver {
        @Override
        public void onReceive(Context c, Intent intent) {
            long now = System.currentTimeMillis();
            if (ACTION.equals(intent.getAction())) {
                add("action " + now);
                return;
            }
            String id = intent.getStringExtra("id");
            if (id == null) return;
            boolean entering = intent.getBooleanExtra(LocationManager.KEY_PROXIMITY_ENTERING, false);
            add("near " + id + " " + (entering ? "1" : "0") + " " + now);
        }
    }

    // ---------------------------------------------------------------- the service

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private JSONObject ask() {
        try {
            return new JSONObject(getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString("ask", "{}"));
        } catch (Exception e) {
            return new JSONObject();
        }
    }

    @Override
    // the <service> and its foregroundServiceType are in each app's own manifest, which the library's Lint can't see
    @SuppressLint("ForegroundServiceType")
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (!isOn(this)) {
            stopSelf();
            return START_NOT_STICKY;
        }
        try {
            if (Build.VERSION.SDK_INT >= 29) startForeground(NOTE, note(ask()), android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION);
            else startForeground(NOTE, note(ask()));
        } catch (Throwable t) {
            // Android 12+ refuses a location service started from the background without the permission
            Log.w(TAG, "sharing couldn't go to the foreground", t);
            stopSelf();
            return START_NOT_STICKY;
        }
        running = this;
        apply();
        if (!rustStarted) {
            rustStarted = true;
            new Thread(() -> {
                try {
                    PlentyRust.load(this);
                    started(getApplicationContext());
                } catch (Throwable t) {
                    Log.w(TAG, "the app couldn't carry on sharing", t);
                }
            }, "plenty-tracking").start();
        }
        return START_STICKY;
    }

    private Notification note(JSONObject p) {
        String channel = p.optString("channel", "sharing");
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null && nm.getNotificationChannel(channel) == null) {
            String name = p.optString("channelName");
            nm.createNotificationChannel(new NotificationChannel(channel, name.isEmpty() ? channel : name,
                NotificationManager.IMPORTANCE_LOW));
        }
        Notification.Builder b = new Notification.Builder(this, channel)
            .setSmallIcon(PlentyRing.icon(this))
            .setContentTitle(p.optString("title"))
            .setContentText(p.optString("text"))
            .setOngoing(true)
            .setOnlyAlertOnce(true);
        Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (open != null) {
            b.setContentIntent(PendingIntent.getActivity(this, 51, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        }
        String action = p.optString("action");
        if (!action.isEmpty()) {
            Intent a = new Intent(ACTION).setComponent(PlentyParts.find(this, Near.class, PlentyParts.RECEIVER));
            PendingIntent pi = PendingIntent.getBroadcast(this, 52, a, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            b.addAction(new Notification.Action.Builder(null, action, pi).build());
        }
        return b.build();
    }

    /** Listens to what the latest ask says. */
    @SuppressLint("MissingPermission")
    void apply() {
        JSONObject p = ask();
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            try {
                nm.notify(NOTE, note(p));
            } catch (Throwable ignored) {
                // notifications off: the service still runs
            }
        }
        LocationManager lm = getSystemService(LocationManager.class);
        boolean allowed = checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED
            || checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED;
        if (lm != null) {
            lm.removeUpdates(this);
            if (allowed) {
                int gps = p.optInt("gps", 0);
                float dist = (float) p.optDouble("dist", 0);
                try {
                    if (gps > 0) {
                        if (lm.isProviderEnabled(LocationManager.GPS_PROVIDER))
                            lm.requestLocationUpdates(LocationManager.GPS_PROVIDER, gps * 1000L, dist, this, Looper.getMainLooper());
                        if (lm.isProviderEnabled(LocationManager.NETWORK_PROVIDER))
                            lm.requestLocationUpdates(LocationManager.NETWORK_PROVIDER, gps * 1000L, dist, this, Looper.getMainLooper());
                    }
                    if (p.optBoolean("passive")) {
                        lm.requestLocationUpdates(LocationManager.PASSIVE_PROVIDER, 0L, 0f, this, Looper.getMainLooper());
                    }
                } catch (Throwable t) {
                    Log.w(TAG, "location couldn't be asked for", t);
                }
                places(lm, p.optJSONArray("places"));
            }
        }
        SensorManager sm = getSystemService(SensorManager.class);
        if (sm != null) {
            Sensor sig = sm.getDefaultSensor(Sensor.TYPE_SIGNIFICANT_MOTION);
            if (motion != null && sig != null) sm.cancelTriggerSensor(motion, sig);
            motion = null;
            if (p.optBoolean("motion") && sig != null) {
                motion = new TriggerEventListener() {
                    @Override
                    public void onTrigger(TriggerEvent event) {
                        add("motion " + System.currentTimeMillis());
                        motion = null;
                    }
                };
                sm.requestTriggerSensor(motion, sig);
            }
            boolean wantAccel = p.optBoolean("accel");
            if (wantAccel != accelOn) {
                if (wantAccel) {
                    Sensor a = sm.getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
                    if (a != null) accelOn = sm.registerListener(this, a, 20000);
                } else {
                    sm.unregisterListener(this);
                    flushAccel();
                    accelOn = false;
                }
            }
        }
    }

    @SuppressLint("MissingPermission")
    private void places(LocationManager lm, JSONArray list) {
        for (int i = 0; i < nearIds.size(); i++) {
            try {
                lm.removeProximityAlert(nearIntent(nearIds.get(i), i));
            } catch (Throwable ignored) {
                // already gone
            }
        }
        nearIds.clear();
        if (list == null) return;
        for (int i = 0; i < list.length() && i < 100; i++) {
            JSONObject o = list.optJSONObject(i);
            if (o == null) continue;
            String id = o.optString("id");
            try {
                lm.addProximityAlert(o.optDouble("lat"), o.optDouble("lon"), (float) o.optDouble("r", 150), -1,
                    nearIntent(id, i));
                nearIds.add(id);
            } catch (Throwable t) {
                Log.w(TAG, "a place couldn't be watched", t);
            }
        }
    }

    private PendingIntent nearIntent(String id, int n) {
        Intent i = new Intent(NEAR).setComponent(PlentyParts.find(this, Near.class, PlentyParts.RECEIVER)).putExtra("id", id);
        return PendingIntent.getBroadcast(this, 600 + n, i, PendingIntent.FLAG_MUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    @Override
    public void onLocationChanged(Location l) {
        String provider = l.getProvider();
        String src = LocationManager.NETWORK_PROVIDER.equals(provider) ? "network"
            : LocationManager.PASSIVE_PROVIDER.equals(provider) ? "passive" : "gps";
        add(String.format(Locale.ROOT, "fix %d %.7f %.7f %.1f %s %s %s", l.getTime(), l.getLatitude(), l.getLongitude(),
            l.hasAccuracy() ? l.getAccuracy() : 999f,
            l.hasSpeed() ? String.format(Locale.ROOT, "%.2f", l.getSpeed()) : "-",
            l.hasBearing() ? String.format(Locale.ROOT, "%.0f", l.getBearing()) : "-", src));
    }

    @Override
    public void onStatusChanged(String provider, int status, Bundle extras) {
        // old Androids only
    }

    @Override
    public void onProviderEnabled(String provider) {
        apply();
    }

    @Override
    public void onProviderDisabled(String provider) {
        // the app's health check says so
    }

    @Override
    public void onSensorChanged(SensorEvent e) {
        // gravity by a low-pass filter; what's left is the push, and its part along the ground
        final float k = 0.9f;
        for (int i = 0; i < 3; i++) gravity[i] = k * gravity[i] + (1 - k) * e.values[i];
        float gx = gravity[0], gy = gravity[1], gz = gravity[2];
        float gn = (float) Math.sqrt(gx * gx + gy * gy + gz * gz);
        float x = e.values[0], y = e.values[1], z = e.values[2];
        float total = (float) Math.sqrt(x * x + y * y + z * z) / SensorManager.GRAVITY_EARTH;
        float lx = x - gx, ly = y - gy, lz = z - gz;
        float ground = 0f;
        if (gn > 1f) {
            float up = (lx * gx + ly * gy + lz * gz) / gn;
            float all = lx * lx + ly * ly + lz * lz;
            ground = (float) Math.sqrt(Math.max(0f, all - up * up)) / SensorManager.GRAVITY_EARTH;
        }
        synchronized (accel) {
            if (accelCount == 0) accelStart = System.currentTimeMillis();
            accel.append(' ').append(String.format(Locale.ROOT, "%.2f,%.2f", total, ground));
            accelCount++;
            if (accelCount >= 50) flushAccelLocked();
        }
    }

    private void flushAccelLocked() {
        if (accelCount > 0) add("accel " + accelStart + " 20" + accel);
        accel.setLength(0);
        accelCount = 0;
    }

    void flushAccel() {
        synchronized (accel) {
            flushAccelLocked();
        }
    }

    @Override
    public void onAccuracyChanged(Sensor sensor, int accuracy) {
        // not needed
    }

    @Override
    public void onDestroy() {
        running = null;
        rustStarted = false;
        LocationManager lm = getSystemService(LocationManager.class);
        if (lm != null) {
            lm.removeUpdates(this);
            for (int i = 0; i < nearIds.size(); i++) {
                try {
                    lm.removeProximityAlert(nearIntent(nearIds.get(i), i));
                } catch (Throwable ignored) {
                    // already gone
                }
            }
        }
        SensorManager sm = getSystemService(SensorManager.class);
        if (sm != null) {
            sm.unregisterListener(this);
            Sensor sig = sm.getDefaultSensor(Sensor.TYPE_SIGNIFICANT_MOTION);
            if (motion != null && sig != null) sm.cancelTriggerSensor(motion, sig);
        }
        try {
            stopForeground(STOP_FOREGROUND_REMOVE);
        } catch (Throwable ignored) {
            // already gone
        }
        super.onDestroy();
    }
}
