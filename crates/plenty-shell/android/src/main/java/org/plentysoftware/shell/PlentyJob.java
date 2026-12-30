package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.os.IBinder;
import android.util.Log;

import org.json.JSONObject;

/**
 * A long job's foreground service (docs/SHELL.md "Long jobs"; plenty_shell::job): it only shows the app's words and a
 * progress bar with a Stop button, so Android keeps the app's process (and the Rust thread doing the work) going in
 * the background. Stop sets a flag the work reads between steps. Special use (Android 14 and newer). No logic here.
 */
public class PlentyJob extends Service {
    static final String TAG = "PlentyJob";
    static final int NOTE = 0x504c4a;
    static final String SHOW = "org.plentysoftware.shell.JOB_SHOW";
    static final String STOP = "org.plentysoftware.shell.JOB_STOP";
    static final String FINISH = "org.plentysoftware.shell.JOB_FINISH";
    /** Android 14's special-use type (ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE). */
    static final int SPECIAL_USE = 0x40000000;

    private static volatile boolean stopAsked;
    private static volatile boolean running;

    // ---------------------------------------------------------------- from Rust

    public static void show(Context c, String json) {
        if (!running) stopAsked = false;
        Intent i = new Intent(SHOW).setComponent(PlentyParts.find(c, PlentyJob.class, PlentyParts.SERVICE))
            .putExtra("progress", json);
        try {
            if (running) c.startService(i);
            else c.startForegroundService(i);
            running = true;
        } catch (Throwable t) {
            Log.w(TAG, "the progress couldn't be shown", t);
        }
    }

    public static boolean stopAsked() {
        return stopAsked;
    }

    /**
     * The job is done. It goes to the service as a command after the last progress, not as stopService: stopped while
     * Android still waits for a just-started service to reach the foreground, the app was closed
     * (ForegroundServiceDidNotStartInTimeException, Recipes' part 3 on the Pixel: a scan's last page).
     */
    public static void finish(Context c) {
        if (!running) return;
        running = false;
        Intent i = new Intent(FINISH).setComponent(PlentyParts.find(c, PlentyJob.class, PlentyParts.SERVICE));
        try {
            c.startService(i);
        } catch (Throwable t) {
            // Android refused the command (the app in the background): stop it outright
            try {
                c.stopService(new Intent().setComponent(PlentyParts.find(c, PlentyJob.class, PlentyParts.SERVICE)));
            } catch (Throwable t2) {
                Log.w(TAG, "the job couldn't be finished", t2);
            }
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
        if (intent != null && STOP.equals(intent.getAction())) {
            stopAsked = true;
            return START_NOT_STICKY;
        }
        if (intent != null && FINISH.equals(intent.getAction())) {
            // after the progress that started it (commands come in order), so it was in the foreground
            if (!running) {
                try {
                    stopForeground(STOP_FOREGROUND_REMOVE);
                } catch (Throwable ignored) {
                    // never got there
                }
                stopSelf();
            }
            return START_NOT_STICKY;
        }
        JSONObject p;
        try {
            p = new JSONObject(intent == null ? "{}" : intent.getStringExtra("progress"));
        } catch (Exception e) {
            p = new JSONObject();
        }
        String channel = p.optString("channel", "job");
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null && nm.getNotificationChannel(channel) == null) {
            String name = p.optString("channelName");
            nm.createNotificationChannel(new NotificationChannel(channel, name.isEmpty() ? channel : name,
                NotificationManager.IMPORTANCE_LOW));
        }
        Intent stop = new Intent(STOP).setComponent(PlentyParts.find(this, PlentyJob.class, PlentyParts.SERVICE));
        PendingIntent stopPi = PendingIntent.getService(this, 30, stop,
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification.Builder b = new Notification.Builder(this, channel)
            .setSmallIcon(PlentyRing.icon(this))
            .setContentTitle(p.optString("title"))
            .setContentText(p.optString("text"))
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .addAction(new Notification.Action.Builder(null, p.optString("stop", "Stop"), stopPi).build());
        int of = p.optInt("of", 0);
        if (of > 0) b.setProgress(of, Math.min(of, Math.max(0, p.optInt("done", 0))), false);
        Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (open != null) {
            String place = p.optString("open");
            if (!place.isEmpty()) open.putExtra("plenty_open", place);
            b.setContentIntent(PendingIntent.getActivity(this, 31, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        }
        try {
            if (Build.VERSION.SDK_INT >= 34) startForeground(NOTE, b.build(), android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            else startForeground(NOTE, b.build());
        } catch (Throwable t) {
            Log.w(TAG, "the job couldn't go to the foreground", t);
        }
        return START_NOT_STICKY;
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
