package org.plentysoftware.shell;

import android.content.Context;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.os.Handler;
import android.os.HandlerThread;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;

/**
 * The phone's step counter (Sensor.TYPE_STEP_COUNTER, Plenty Health on Android 8 to 13, branch health-core): the
 * steps since the phone last started. No logic here: Rust asks for the count now and then (at app open and from
 * background work) and keeps the differences. The listener runs on its own short-lived thread, so asking works from
 * any thread, with or without the app's screen.
 */
public final class PlentySteps {
    private PlentySteps() {}

    private static Sensor sensor(SensorManager m) {
        return m == null ? null : m.getDefaultSensor(Sensor.TYPE_STEP_COUNTER);
    }

    /** Whether the phone has a step counter. */
    public static boolean has(Context c) {
        SensorManager m = (SensorManager) c.getApplicationContext().getSystemService(Context.SENSOR_SERVICE);
        return sensor(m) != null;
    }

    /**
     * The count since the phone started, waiting up to waitMs for the sensor's first reading; -1 without a step
     * counter, without the permission (Android 10 and newer), or when nothing came in time.
     */
    public static long count(Context c, long waitMs) {
        SensorManager m = (SensorManager) c.getApplicationContext().getSystemService(Context.SENSOR_SERVICE);
        Sensor s = sensor(m);
        if (s == null) return -1;
        final AtomicLong got = new AtomicLong(-1);
        final CountDownLatch first = new CountDownLatch(1);
        SensorEventListener l = new SensorEventListener() {
            @Override
            public void onSensorChanged(SensorEvent e) {
                if (e.values.length > 0) {
                    got.set((long) e.values[0]);
                    first.countDown();
                }
            }

            @Override
            public void onAccuracyChanged(Sensor sensor, int accuracy) {}
        };
        HandlerThread t = new HandlerThread("plenty-steps");
        t.start();
        try {
            if (!m.registerListener(l, s, SensorManager.SENSOR_DELAY_NORMAL, new Handler(t.getLooper()))) return -1;
            first.await(Math.max(0, waitMs), TimeUnit.MILLISECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } catch (SecurityException e) {
            return -1;
        } finally {
            m.unregisterListener(l);
            t.quitSafely();
        }
        return got.get();
    }
}
