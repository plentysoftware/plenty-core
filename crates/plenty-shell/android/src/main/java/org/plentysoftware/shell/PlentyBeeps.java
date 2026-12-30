package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.media.AudioManager;
import android.media.ToneGenerator;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Beeps at planned times (docs/SHELL.md "beeps", plenty_shell::beeps): Plenty Clock's interval timer. A foreground
 * service that holds the phone awake, beeps each step's beeps on the alarm stream when its time comes, and shows a
 * notification counting down to the step's end with a Stop button. When the last step has beeped, or Stop is tapped,
 * it ends and tells the app's Rust ("beeps", 1 when stopped). No logic here: the steps are Rust's.
 */
public class PlentyBeeps extends Service {
    static final String TAG = "PlentyBeeps";
    static final String STOP = "org.plentysoftware.shell.BEEPS_STOP";
    static final int NOTE = 0x504c42;

    private static volatile PlentyBeeps running;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private JSONObject run;
    private int done = -1;
    private ToneGenerator tone;
    private PowerManager.WakeLock wake;

    /** Starts a run (from Rust), replacing any run going. */
    public static void begin(Context c, String json) {
        Intent i = new Intent(c, PlentyBeeps.class).putExtra("run", json);
        i.setComponent(PlentyParts.find(c, PlentyBeeps.class, PlentyParts.SERVICE));
        try {
            c.startForegroundService(i);
        } catch (Throwable t) {
            Log.w(TAG, "the beeps couldn't start", t);
        }
    }

    /** Stops the run (from Rust: the app already knows). */
    public static void end(Context c) {
        PlentyBeeps b = running;
        if (b != null) b.finish(false, false);
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        running = this;
        if (intent != null && STOP.equals(intent.getAction())) {
            foreground(new Notification.Builder(this, channel("beeps", "")).setSmallIcon(PlentyRing.icon(this)).build());
            finish(true, true);
            return START_NOT_STICKY;
        }
        JSONObject r = null;
        try {
            r = new JSONObject(intent == null ? "" : intent.getStringExtra("run"));
        } catch (Exception ignored) {
            // nothing to run
        }
        JSONArray steps = r == null ? null : r.optJSONArray("steps");
        if (steps == null || steps.length() == 0) {
            foreground(new Notification.Builder(this, channel("beeps", "")).setSmallIcon(PlentyRing.icon(this)).build());
            finish(false, false);
            return START_NOT_STICKY;
        }
        handler.removeCallbacksAndMessages(null);
        run = r;
        done = -1;
        foreground(note(-1));
        if (tone == null) {
            try {
                tone = new ToneGenerator(AudioManager.STREAM_ALARM, 90);
            } catch (Throwable t) {
                tone = null;
            }
        }
        PowerManager pm = getSystemService(PowerManager.class);
        if (wake == null && pm != null) {
            wake = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "plenty:beeps");
            long last = steps.optJSONObject(steps.length() - 1) == null ? 0 : steps.optJSONObject(steps.length() - 1).optLong("at");
            wake.acquire(Math.max(60_000L, last - System.currentTimeMillis() + 60_000L));
        }
        tick();
        return START_NOT_STICKY;
    }

    private void tick() {
        JSONObject r = run;
        if (r == null) return;
        JSONArray steps = r.optJSONArray("steps");
        if (steps == null) return;
        long now = System.currentTimeMillis();
        int at = -1;
        for (int i = 0; i < steps.length(); i++) {
            JSONObject s = steps.optJSONObject(i);
            if (s != null && s.optLong("at") <= now) at = i;
        }
        if (at > done) {
            done = at;
            JSONObject s = steps.optJSONObject(at);
            beep(s == null ? 0 : s.optInt("beeps"));
            NotificationManager nm = getSystemService(NotificationManager.class);
            try {
                if (nm != null) nm.notify(NOTE, note(at));
            } catch (Throwable ignored) {
                // notifications off: the beeps still go
            }
            if (at == steps.length() - 1) {
                handler.postDelayed(() -> finish(false, true), 1500);
                return;
            }
        }
        handler.postDelayed(this::tick, 200);
    }

    private void beep(int n) {
        ToneGenerator t = tone;
        if (t == null) return;
        for (int i = 0; i < Math.min(5, n); i++) {
            handler.postDelayed(() -> {
                try {
                    t.startTone(ToneGenerator.TONE_PROP_BEEP, 220);
                } catch (Throwable ignored) {
                    // released
                }
            }, i * 330L);
        }
    }

    private Notification note(int step) {
        JSONObject r = run;
        String ch = r == null ? "beeps" : r.optString("channel", "beeps");
        Notification.Builder b = new Notification.Builder(this, channel(ch, r == null ? "" : r.optString("title")))
            .setSmallIcon(PlentyRing.icon(this))
            .setContentTitle(r == null ? "" : r.optString("title"))
            .setOngoing(true)
            .setOnlyAlertOnce(true);
        JSONArray steps = r == null ? null : r.optJSONArray("steps");
        JSONObject s = steps == null || step < 0 ? null : steps.optJSONObject(step);
        if (s != null) {
            b.setContentText(s.optString("text"));
            long until = s.optLong("until");
            if (until > 0 && step < steps.length() - 1) {
                b.setWhen(until).setShowWhen(true).setUsesChronometer(true);
                b.setChronometerCountDown(true);
            }
        }
        Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (open != null) {
            String place = r == null ? "" : r.optString("open");
            if (!place.isEmpty()) open.putExtra("plenty_open", place).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            b.setContentIntent(PendingIntent.getActivity(this, NOTE, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        }
        Intent stop = new Intent(STOP).setComponent(PlentyParts.find(this, PlentyBeeps.class, PlentyParts.SERVICE));
        String words = r == null ? "Stop" : r.optString("stop", "Stop");
        b.addAction(new Notification.Action.Builder(null, words, PendingIntent.getService(this, NOTE, stop,
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT)).build());
        return b.build();
    }

    /** The channel; made quiet if the app hasn't made it, so the notification always shows. */
    private String channel(String id, String name) {
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null && nm.getNotificationChannel(id) == null) {
            NotificationChannel ch = new NotificationChannel(id, name.isEmpty() ? id : name, NotificationManager.IMPORTANCE_LOW);
            nm.createNotificationChannel(ch);
        }
        return id;
    }

    // the <service> and its foregroundServiceType are in each app's own manifest, which the library's Lint can't see
    @SuppressLint("ForegroundServiceType")
    private void foreground(Notification n) {
        if (Build.VERSION.SDK_INT >= 34) {
            int[] tries = {
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SYSTEM_EXEMPTED,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
            };
            for (int type : tries) {
                try {
                    startForeground(NOTE, n, type);
                    return;
                } catch (Throwable t) {
                    Log.w(TAG, "foreground type refused: " + type);
                }
            }
        }
        try {
            startForeground(NOTE, n);
        } catch (Throwable t) {
            Log.w(TAG, "the beeps couldn't show", t);
        }
    }

    /** Everything stops; the app is told unless it stopped it itself. */
    private void finish(boolean stopped, boolean tell) {
        handler.removeCallbacksAndMessages(null);
        run = null;
        running = null;
        if (tone != null) {
            tone.release();
            tone = null;
        }
        if (wake != null && wake.isHeld()) wake.release();
        wake = null;
        try {
            stopForeground(STOP_FOREGROUND_REMOVE);
        } catch (Throwable ignored) {
            // already gone
        }
        stopSelf();
        if (tell) PlentyAlarm.tell(this, "beeps", "", stopped ? 1 : 0);
    }

    @Override
    public void onDestroy() {
        handler.removeCallbacksAndMessages(null);
        if (tone != null) {
            tone.release();
            tone = null;
        }
        if (wake != null && wake.isHeld()) wake.release();
        wake = null;
        running = null;
        super.onDestroy();
    }
}
