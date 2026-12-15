package org.plentysoftware.shell;

import android.app.Activity;
import android.content.Context;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.os.SystemClock;

/**
 * The light sensor while a screen asks for it (Plenty Plants' light meter, branch plants-core): readings in lux,
 * kept as the latest one and when it came. No logic here: Rust asks {@link #lightLux()} every so often, keeps the
 * readings and decides. Nothing needs a permission.
 */
public final class PlentySensor {
    private PlentySensor() {}

    private static SensorManager manager;
    private static SensorEventListener listener;
    private static volatile float lux = -1f;
    private static volatile long at;

    /** Whether the phone has a light sensor. */
    public static boolean hasLight(Activity a) {
        SensorManager m = (SensorManager) a.getSystemService(Context.SENSOR_SERVICE);
        return m != null && m.getDefaultSensor(Sensor.TYPE_LIGHT) != null;
    }

    /** Starts listening (about five readings a second); false when there's no light sensor. Again does nothing. */
    public static synchronized boolean startLight(Activity a) {
        if (listener != null) return true;
        SensorManager m = (SensorManager) a.getApplicationContext().getSystemService(Context.SENSOR_SERVICE);
        Sensor s = m == null ? null : m.getDefaultSensor(Sensor.TYPE_LIGHT);
        if (s == null) return false;
        SensorEventListener l = new SensorEventListener() {
            @Override
            public void onSensorChanged(SensorEvent e) {
                if (e.values.length > 0) {
                    lux = e.values[0];
                    at = SystemClock.elapsedRealtime();
                }
            }

            @Override
            public void onAccuracyChanged(Sensor sensor, int accuracy) {}
        };
        if (!m.registerListener(l, s, SensorManager.SENSOR_DELAY_UI)) return false;
        manager = m;
        listener = l;
        return true;
    }

    /** Stops listening (the screen closed or went to the background). */
    public static synchronized void stopLight() {
        if (manager != null && listener != null) manager.unregisterListener(listener);
        manager = null;
        listener = null;
        lux = -1f;
        at = 0;
    }

    /** The latest reading in lux, or -1 before the first. */
    public static float lightLux() {
        return lux;
    }

    /** How long ago the latest reading came, in milliseconds (-1 before the first). */
    public static long lightAge() {
        long t = at;
        return t == 0 ? -1 : SystemClock.elapsedRealtime() - t;
    }
}
