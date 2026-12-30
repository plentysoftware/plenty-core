package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;
import android.os.IBinder;
import android.util.Log;

import org.json.JSONObject;

/**
 * Listening in the background (docs/SHELL.md "Listening"; plenty_shell::listen): a quiet foreground service that only
 * shows the app's words, so Android keeps the app's process (and the Rust thread holding Plenty Connect's live
 * channel) going. When Android starts it again by itself, or after a restart (Boot), it loads the app's Rust and hands
 * the app's background hook the job "plenty-listen". Special use (Android 14 and newer). No logic here.
 */
public class PlentyListen extends Service {
    static final String TAG = "PlentyListen";
    static final int NOTE = 0x504c4c;
    static final String PREFS = "plenty_listen";
    /** Android 14's special-use type (ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE). */
    static final int SPECIAL_USE = 0x40000000;

    private static volatile boolean running;

    static native boolean started(Context c);

    // ---------------------------------------------------------------- from Rust

    public static void start(Context c, String json) {
        c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString("words", json).putBoolean("on", true).apply();
        Intent i = new Intent().setComponent(PlentyParts.find(c, PlentyListen.class, PlentyParts.SERVICE));
        try {
            if (running) c.startService(i);
            else c.startForegroundService(i);
        } catch (Throwable t) {
            Log.w(TAG, "listening couldn't start", t);
        }
    }

    public static void stop(Context c) {
        c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean("on", false).apply();
        try {
            c.stopService(new Intent().setComponent(PlentyParts.find(c, PlentyListen.class, PlentyParts.SERVICE)));
        } catch (Throwable t) {
            Log.w(TAG, "listening couldn't stop", t);
        }
    }

    public static boolean isOn(Context c) {
        return c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean("on", false);
    }

    /** After a restart or an update: listening carries on if it was on. */
    public static class Boot extends BroadcastReceiver {
        @Override
        public void onReceive(Context c, Intent intent) {
            if (!isOn(c)) return;
            String words = c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString("words", "{}");
            start(c, words);
        }
    }

    // ---------------------------------------------------------------- the service

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    // the <service> and its foregroundServiceType are in each app's own manifest, which the library's Lint can't see
    @SuppressLint("ForegroundServiceType")
    public int onStartCommand(Intent intent, int flags, int startId) {
        SharedPreferences prefs = getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        if (!prefs.getBoolean("on", false)) {
            stopSelf();
            return START_NOT_STICKY;
        }
        JSONObject p;
        try {
            p = new JSONObject(prefs.getString("words", "{}"));
        } catch (Exception e) {
            p = new JSONObject();
        }
        String channel = p.optString("channel", "listening");
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null && nm.getNotificationChannel(channel) == null) {
            String name = p.optString("channelName");
            nm.createNotificationChannel(new NotificationChannel(channel, name.isEmpty() ? channel : name,
                NotificationManager.IMPORTANCE_MIN));
        }
        Notification.Builder b = new Notification.Builder(this, channel)
            .setSmallIcon(PlentyRing.icon(this))
            .setContentTitle(p.optString("title"))
            .setContentText(p.optString("text"))
            .setOngoing(true)
            .setOnlyAlertOnce(true);
        Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (open != null) {
            String place = p.optString("open");
            if (!place.isEmpty()) open.putExtra("plenty_open", place);
            b.setContentIntent(PendingIntent.getActivity(this, 41, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        }
        try {
            if (Build.VERSION.SDK_INT >= 34) startForeground(NOTE, b.build(), android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            else startForeground(NOTE, b.build());
        } catch (Throwable t) {
            Log.w(TAG, "listening couldn't go to the foreground", t);
        }
        if (!running) {
            running = true;
            // the app's Rust starts listening on its own thread (it does nothing if it's listening already)
            new Thread(() -> {
                try {
                    PlentyRust.load(this);
                    started(getApplicationContext());
                } catch (Throwable t) {
                    Log.w(TAG, "the app couldn't start listening", t);
                }
            }, "plenty-listen").start();
        }
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        running = false;
        try {
            stopForeground(STOP_FOREGROUND_REMOVE);
        } catch (Throwable ignored) {
            // already gone
        }
        super.onDestroy();
    }
}
