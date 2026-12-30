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
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaPlayer;
import android.media.RingtoneManager;
import android.media.ToneGenerator;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.UserManager;
import android.os.VibrationAttributes;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Ringing (docs/SHELL.md "Alarms and ringing"): a foreground service (system exempted, and media playback) that
 * plays a ring's sound on the alarm stream at the alarm volume (Do Not Disturb lets alarms through; the media volume
 * doesn't matter), fading in from a level that's never 0, as plenty_shell::alarm::Ring::volume_at says. If the sound
 * can't play: the phone's alarm sound, then any alarm sound on the phone, then a beep: never silent. It vibrates the
 * ring's waveform, holds a wake lock, shows the ringing screen over the lock screen (a full-screen notification), and
 * hands Stop, Snooze, volume keys, a flip and shakes to the app's Rust. "Stop ringing after" stops the sound and
 * vibration only. Works with the app's screen closed and before the first unlock. Not final, for an app's stub.
 */
public class PlentyRing extends Service {
    static final String TAG = "PlentyRing";
    static final int NOTE = 0x504c52;
    static final String START = "org.plentysoftware.shell.RING_START";
    static final String STOP = "org.plentysoftware.shell.RING_STOP";
    static final String SNOOZE = "org.plentysoftware.shell.RING_SNOOZE";

    private static volatile PlentyRing running;
    private static volatile JSONObject ringing;

    private final Handler handler = new Handler(Looper.getMainLooper());
    private MediaPlayer player;
    private ToneGenerator tone;
    private Vibrator vibrator;
    private PowerManager.WakeLock wake;
    private AudioFocusRequest focus;
    private SensorManager sensors;
    private SensorEventListener watcher;
    private List<Uri> sounds = new ArrayList<>();
    private long started;

    // ---------------------------------------------------------------- from Rust and the shell

    /** Rings this ring (its JSON) now. */
    public static void start(Context c, String json) {
        Intent i = new Intent(START).setComponent(PlentyParts.find(c, PlentyRing.class, PlentyParts.SERVICE))
            .putExtra("ring", json);
        try {
            c.startForegroundService(i);
        } catch (Throwable t) {
            Log.w(TAG, "the ringing couldn't start", t);
        }
    }

    /** Stops whatever is ringing. */
    public static void stopRinging(Context c) {
        final PlentyRing r = running;
        if (r != null) new Handler(Looper.getMainLooper()).post(r::end);
    }

    /** The id ringing now, or null. */
    public static String ringingId() {
        JSONObject r = ringing;
        return r == null ? null : r.optString("id");
    }

    /** The ring ringing now, for the ringing screen. */
    static JSONObject current() {
        return ringing;
    }

    /** Stop or Snooze, from the ringing screen or the notification: the ringing stops first, then Rust decides. */
    static void answer(Context c, String what) {
        String id = ringingId();
        JSONObject now = ringing;
        PlentyRing r = running;
        boolean handed = r != null && r.handedOver;
        if (r != null) r.end();
        // snoozed while another app plays (Plenty Music's wake-up music): it pauses, ready for the next ring
        JSONObject h = now == null ? null : now.optJSONObject("hand_over");
        if ("snooze".equals(what) && handed && h != null && !h.optString("pause_action").isEmpty()) {
            try {
                c.sendBroadcast(new Intent(h.optString("pause_action")).setPackage(h.optString("package")));
            } catch (Throwable t) {
                Log.w(TAG, "the other app couldn't be told to pause", t);
            }
        }
        if (id != null) PlentyAlarm.tell(c, what, id, 0);
    }

    // ---------------------------------------------------------------- handing the sound over (Plenty Music)

    /** How long the ring waits for the other app before its own sound plays (plenty_shell::alarm::HAND_OVER_WAIT_SECS). */
    static final long HAND_OVER_WAIT_MS = 15_000L;
    /** The ring whose sound the other app was asked to play (asked once for each ring). */
    private static volatile String askedFor;
    /** Waiting for the other app to say it plays. */
    private boolean handingOver;
    /** The other app said it plays. */
    private boolean handedOver;
    private final Runnable handOverFallback = this::handOverFailed;

    /** Asks the other app to play the ringing ring's sound, once for each ring: from the ringing screen (an activity,
     *  which Android always lets start another), from Rust's ring::hand_over on the app's own ringing screen, and
     *  once from the service (allowed while the ringing screen shows). No logic here: plenty_shell::alarm::HandOver. */
    public static void handOverNow(Context c) {
        JSONObject r = ringing;
        PlentyRing s = running;
        if (r == null || s == null || !s.handingOver) return;
        JSONObject h = r.optJSONObject("hand_over");
        if (h == null || r.optString("id").equals(askedFor)) return;
        Intent i = new Intent().setComponent(new android.content.ComponentName(c, PlentyPick.class))
            .putExtra("kind", "handover")
            .putExtra("ring", r.optString("id"))
            .putExtra("package", h.optString("package"))
            .putExtra("action", h.optString("action"))
            .putExtra("play", h.optString("play"))
            .putExtra("fade", h.optInt("fade_secs", 30));
        if (!(c instanceof android.app.Activity)) i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        try {
            c.startActivity(i);
        } catch (Throwable t) {
            Log.w(TAG, "the other app couldn't be asked to play", t);
        }
    }

    /** PlentyPick, as it asks the other app: true the first time for this ring (it goes ahead), false after. */
    static synchronized boolean claimHandOver(String id) {
        JSONObject r = ringing;
        if (id == null || r == null || !id.equals(r.optString("id")) || id.equals(askedFor)) return false;
        askedFor = id;
        return true;
    }

    /** The other app's answer: playing (the wait ends, the ring keeps vibrating and showing), or not (the ring's own
     *  sound plays now). */
    static void handedOver(final boolean playing) {
        new Handler(Looper.getMainLooper()).post(() -> {
            PlentyRing s = running;
            if (s == null || !s.handingOver) return;
            if (playing) {
                s.handler.removeCallbacks(s.handOverFallback);
                s.handingOver = false;
                s.handedOver = true;
                Log.i(TAG, "the other app plays");
            } else {
                s.handOverFailed();
            }
        });
    }

    /** The other app didn't start in time, or can't play: the ring's own sound, from the start of its fade. */
    private void handOverFailed() {
        JSONObject r = ringing;
        if (r == null || !handingOver) return;
        handingOver = false;
        handler.removeCallbacks(handOverFallback);
        Log.i(TAG, "the other app didn't play: the ring's own sound");
        started = System.currentTimeMillis();
        playOwn(r);
    }

    // ---------------------------------------------------------------- the service

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        String action = intent == null ? null : intent.getAction();
        if (STOP.equals(action) || SNOOZE.equals(action)) {
            if (ringing == null) stopSelf();
            else answer(this, STOP.equals(action) ? "stop" : "snooze");
            return START_NOT_STICKY;
        }
        JSONObject r = null;
        try {
            r = new JSONObject(intent == null ? "" : intent.getStringExtra("ring"));
        } catch (Exception ignored) {
            // nothing to ring
        }
        running = this;
        if (r == null || r.optString("id").isEmpty()) {
            // Android insists on a foreground notification once asked: show one, then stop
            foreground(new Notification.Builder(this, channel(new JSONObject())).setSmallIcon(icon(this)).build());
            end();
            return START_NOT_STICKY;
        }
        JSONObject now = ringing;
        if (now != null && now.optString("id").equals(r.optString("id"))) {
            // the same ring again (an older version's alarm as well as the new one): it's already ringing
            foreground(notification(now));
            return START_NOT_STICKY;
        }
        quiet();
        ringing = r;
        started = System.currentTimeMillis();
        foreground(notification(r));
        hold(r);
        play(r);
        vibrate(r.optJSONObject("vibration"));
        watch(r);
        int after = r.optInt("stop_after_min", 0);
        if (after > 0) handler.postDelayed(this::timedOut, after * 60_000L);
        // the screen comes from the full-screen notification (Android blocks starting it from here: found on the
        // Pixel 9a)
        Log.i(TAG, "ringing");
        return START_NOT_STICKY;
    }

    // the <service> and its foregroundServiceType are in each app's own manifest, which the library's Lint can't see
    @SuppressLint("ForegroundServiceType")
    private void foreground(Notification n) {
        if (Build.VERSION.SDK_INT >= 34) {
            int[] tries = {
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SYSTEM_EXEMPTED | ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SYSTEM_EXEMPTED,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
            };
            for (int type : tries) {
                try {
                    startForeground(NOTE, n, type);
                    return;
                } catch (Throwable t) {
                    Log.w(TAG, "foreground type refused: " + type, t);
                }
            }
        }
        try {
            startForeground(NOTE, n);
        } catch (Throwable t) {
            Log.w(TAG, "the ringing couldn't be shown", t);
        }
    }

    /** "Stop ringing after" ran out: the sound and vibration stop; the plan is untouched. */
    private void timedOut() {
        String id = ringingId();
        end();
        if (id != null) PlentyAlarm.tell(this, "timed_out", id, 0);
    }

    /** Everything stops: sound, vibration, sensors, the screen and the notification. */
    void end() {
        quiet();
        ringing = null;
        PlentyRingScreen.closeAll();
        try {
            stopForeground(STOP_FOREGROUND_REMOVE);
        } catch (Throwable ignored) {
            // already gone
        }
        stopSelf();
        if (running == this) running = null;
    }

    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    private void quiet() {
        handler.removeCallbacksAndMessages(null);
        if (player != null) {
            try {
                player.stop();
            } catch (Throwable ignored) {
                // never started
            }
            player.release();
            player = null;
        }
        if (tone != null) {
            tone.release();
            tone = null;
        }
        if (vibrator != null) {
            if (this.checkSelfPermission(android.Manifest.permission.VIBRATE) == android.content.pm.PackageManager.PERMISSION_GRANTED) vibrator.cancel();
            vibrator = null;
        }
        if (sensors != null && watcher != null) sensors.unregisterListener(watcher);
        watcher = null;
        AudioManager am = getSystemService(AudioManager.class);
        if (focus != null && am != null) am.abandonAudioFocusRequest(focus);
        focus = null;
        if (wake != null && wake.isHeld()) wake.release();
        wake = null;
    }

    @Override
    public void onDestroy() {
        quiet();
        ringing = null;
        if (running == this) running = null;
        PlentyRingScreen.closeAll();
        super.onDestroy();
    }

    // ---------------------------------------------------------------- the wake lock

    private void hold(JSONObject r) {
        PowerManager pm = getSystemService(PowerManager.class);
        if (pm == null) return;
        wake = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "plenty:ring");
        int after = r.optInt("stop_after_min", 0);
        wake.acquire((after > 0 ? after + 1 : 60) * 60_000L);
    }

    // ---------------------------------------------------------------- the sound

    private static final AudioAttributes ALARM = new AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_ALARM).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build();

    private void play(JSONObject r) {
        handingOver = false;
        handedOver = false;
        JSONObject h = r.optJSONObject("hand_over");
        UserManager um = getSystemService(UserManager.class);
        boolean unlocked = um == null || um.isUserUnlocked();
        if (h != null && !h.optString("package").isEmpty() && unlocked) {
            // another app plays (Plenty Music's wake-up music); its own sound if it hasn't started in 15 seconds
            handingOver = true;
            handler.postDelayed(handOverFallback, HAND_OVER_WAIT_MS);
            handler.postDelayed(() -> handOverNow(this), 1500);
            return;
        }
        playOwn(r);
    }

    /** The ring's own sound, on the alarm stream. */
    private void playOwn(JSONObject r) {
        AudioManager am = getSystemService(AudioManager.class);
        if (am != null) {
            focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT).setAudioAttributes(ALARM).build();
            am.requestAudioFocus(focus);
        }
        sounds = new ArrayList<>();
        String chosen = r.optString("sound");
        if (!chosen.isEmpty()) sounds.add(Uri.parse(chosen));
        Uri actual = RingtoneManager.getActualDefaultRingtoneUri(this, RingtoneManager.TYPE_ALARM);
        if (actual != null) sounds.add(actual);
        for (int type : new int[] {RingtoneManager.TYPE_ALARM, RingtoneManager.TYPE_RINGTONE}) {
            Uri d = RingtoneManager.getDefaultUri(type);
            if (d != null) sounds.add(d);
        }
        // the phone's own alarm sound files, readable before the first unlock when nothing else is
        for (String dir : new String[] {"/product/media/audio/alarms", "/system/media/audio/alarms",
            "/system/product/media/audio/alarms", "/product/media/audio/ringtones", "/system/media/audio/ringtones"}) {
            File[] files = new File(dir).listFiles();
            if (files == null) continue;
            Arrays.sort(files);
            for (File f : files) if (f.isFile()) sounds.add(Uri.fromFile(f));
            if (files.length > 0) break;
        }
        playFrom(0);
        fade();
    }

    /** Tries each sound in turn until one plays; with none, a beep. */
    private void playFrom(int first) {
        JSONObject r = ringing;
        if (r == null) return;
        for (int i = first; i < sounds.size(); i++) {
            MediaPlayer mp = new MediaPlayer();
            try {
                mp.setAudioAttributes(ALARM);
                mp.setDataSource(this, sounds.get(i));
                mp.setLooping(true);
                float v = volumeNow(r);
                mp.setVolume(v, v);
                mp.prepare();
                final int next = i + 1;
                mp.setOnErrorListener((p, what, extra) -> {
                    // stopped playing: the next sound
                    handler.post(() -> {
                        if (player == p) {
                            p.release();
                            player = null;
                            playFrom(next);
                        }
                    });
                    return true;
                });
                mp.start();
                player = mp;
                if (i > 0) Log.i(TAG, "sound " + (i + 1) + " of " + sounds.size() + " plays (the ones before couldn't)");
                return;
            } catch (Throwable t) {
                mp.release();
            }
        }
        beep();
    }

    private void beep() {
        Log.w(TAG, "no sound could play: beeping");
        try {
            tone = new ToneGenerator(AudioManager.STREAM_ALARM, ToneGenerator.MAX_VOLUME);
        } catch (Throwable t) {
            return;
        }
        handler.post(new Runnable() {
            @Override
            public void run() {
                if (tone == null) return;
                tone.startTone(ToneGenerator.TONE_CDMA_ALERT_NETWORK_LITE, 900);
                handler.postDelayed(this, 1500);
            }
        });
    }

    /** plenty_shell::alarm::Ring::volume_at, here: from fade_from (never under 0.05) to full over fade_secs. */
    private float volumeNow(JSONObject r) {
        int secs = Math.min(600, Math.max(0, r.optInt("fade_secs", 0)));
        if (secs == 0) return 1f;
        float from = (float) r.optDouble("fade_from", 1.0);
        if (Float.isNaN(from)) from = 0.05f;
        from = Math.max(0.05f, Math.min(1f, from));
        float done = Math.min(1f, (System.currentTimeMillis() - started) / 1000f / secs);
        return Math.max(0.05f, Math.min(1f, from + (1f - from) * done));
    }

    private void fade() {
        handler.postDelayed(new Runnable() {
            @Override
            public void run() {
                JSONObject r = ringing;
                if (r == null) return;
                float v = volumeNow(r);
                try {
                    if (player != null) player.setVolume(v, v);
                } catch (Throwable ignored) {
                    // the player went: the next sound has its own level
                }
                if (v < 1f) handler.postDelayed(this, 1000);
            }
        }, 1000);
    }

    // ---------------------------------------------------------------- vibration

    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    @SuppressWarnings("deprecation")
    private void vibrate(JSONObject v) {
        if (v == null || this.checkSelfPermission(android.Manifest.permission.VIBRATE) != android.content.pm.PackageManager.PERMISSION_GRANTED) return;
        JSONArray t = v.optJSONArray("timings");
        if (t == null || t.length() == 0) return;
        long[] timings = new long[t.length()];
        for (int i = 0; i < timings.length; i++) timings[i] = Math.max(0, t.optLong(i));
        JSONArray a = v.optJSONArray("amplitudes");
        Vibrator vib = Build.VERSION.SDK_INT >= 31
            ? getSystemService(VibratorManager.class).getDefaultVibrator()
            : getSystemService(Vibrator.class);
        if (vib == null || !vib.hasVibrator()) return;
        try {
            VibrationEffect e;
            if (a != null && a.length() == timings.length && vib.hasAmplitudeControl()) {
                int[] amps = new int[timings.length];
                for (int i = 0; i < amps.length; i++) amps[i] = Math.max(0, Math.min(255, a.optInt(i)));
                e = VibrationEffect.createWaveform(timings, amps, 0);
            } else {
                e = VibrationEffect.createWaveform(timings, 0);
            }
            if (Build.VERSION.SDK_INT >= 33) {
                vib.vibrate(e, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_ALARM));
            } else {
                vib.vibrate(e, ALARM);
            }
            vibrator = vib;
        } catch (Throwable t2) {
            Log.w(TAG, "the vibration couldn't start", t2);
        }
    }

    // ---------------------------------------------------------------- flip and shake

    private void watch(JSONObject r) {
        final boolean flip = r.optBoolean("flip"), shake = r.optBoolean("shake");
        if (!flip && !shake) return;
        sensors = getSystemService(SensorManager.class);
        Sensor s = sensors == null ? null : sensors.getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
        if (s == null) return;
        final String id = r.optString("id");
        watcher = new SensorEventListener() {
            long lastShake;
            int shakes;
            boolean faceUpSeen, flipped;
            long downSince;

            @Override
            public void onSensorChanged(SensorEvent e) {
                float x = e.values[0], y = e.values[1], z = e.values[2];
                long now = System.currentTimeMillis();
                if (shake) {
                    // a firm shake, well over the pull of gravity, at most one a quarter of a second (the Kotlin's)
                    double g = Math.sqrt(x * x + y * y + z * z) / SensorManager.GRAVITY_EARTH;
                    if (g > 2.6 && now - lastShake > 250) {
                        lastShake = now;
                        shakes++;
                        PlentyAlarm.tell(PlentyRing.this, "shake", id, shakes);
                    }
                }
                if (flip && !flipped) {
                    // turned over: face up first, then face down for most of a second
                    if (z > -3f) {
                        faceUpSeen = true;
                        downSince = 0;
                    } else if (faceUpSeen && z <= -8.5f) {
                        if (downSince == 0) downSince = now;
                        else if (now - downSince > 800) {
                            flipped = true;
                            PlentyAlarm.tell(PlentyRing.this, "flip", id, 0);
                        }
                    }
                }
            }

            @Override
            public void onAccuracyChanged(Sensor sensor, int accuracy) {}
        };
        sensors.registerListener(watcher, s, SensorManager.SENSOR_DELAY_GAME, handler);
    }

    // ---------------------------------------------------------------- the notification and the screen

    /** The ringing screen: the shell's plain one, or (asked for, and unlocked since the start) the app's own. */
    private Intent screen(JSONObject r) {
        UserManager um = getSystemService(UserManager.class);
        boolean unlocked = um == null || um.isUserUnlocked();
        if (r.optBoolean("app_screen") && unlocked) {
            Intent o = getPackageManager().getLaunchIntentForPackage(getPackageName());
            if (o != null) return o.putExtra("plenty_open", "ringing");
        }
        return new Intent().setComponent(PlentyParts.find(this, PlentyRingScreen.class, PlentyParts.ACTIVITY));
    }

    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    private Notification notification(JSONObject r) {
        Intent show = screen(r).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_NO_USER_ACTION);
        PendingIntent full = PendingIntent.getActivity(this, 2, show,
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification.Builder b = new Notification.Builder(this, channel(r))
            .setSmallIcon(icon(this))
            .setContentTitle(r.optString("title"))
            .setContentText(r.optString("text"))
            .setCategory(Notification.CATEGORY_ALARM)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setContentIntent(full)
            .setColor(0xFF000000 | r.optInt("accent", 0xFFC107))
            .setOngoing(true);
        // the full-screen ringing screen where Android allows it (Android 14 asks the person); else a plain notice
        NotificationManager fsm = getSystemService(NotificationManager.class);
        if (this.checkSelfPermission(android.Manifest.permission.USE_FULL_SCREEN_INTENT) == android.content.pm.PackageManager.PERMISSION_GRANTED
            && (Build.VERSION.SDK_INT < 34 || (fsm != null && fsm.canUseFullScreenIntent()))) {
            b.setFullScreenIntent(full, true);
        }
        String snooze = r.optString("snooze");
        if (!snooze.isEmpty()) b.addAction(new Notification.Action.Builder(null, snooze, action(SNOOZE, 11)).build());
        String stop = r.optString("stop");
        // "Prove you're awake": Stop opens the app's ringing screen, where it's proved (only the app's own screen
        // can; before the first unlock the plain screen shows and Stop stops)
        boolean opens = r.optBoolean("stop_opens") && "ringing".equals(show.getStringExtra("plenty_open"));
        b.addAction(new Notification.Action.Builder(null, stop.isEmpty() ? "Stop" : stop, opens ? full : action(STOP, 10)).build());
        return b.build();
    }

    private PendingIntent action(String what, int request) {
        Intent i = new Intent(what).setComponent(PlentyParts.find(this, PlentyRing.class, PlentyParts.SERVICE));
        return PendingIntent.getService(this, request, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** The ring's channel; made (silent, high, through Do Not Disturb) if the app hasn't made it, so it always shows. */
    private String channel(JSONObject r) {
        String id = r.optString("channel", "ringing");
        if (id.isEmpty()) id = "ringing";
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null && nm.getNotificationChannel(id) == null) {
            String name = r.optString("title");
            NotificationChannel ch = new NotificationChannel(id, name.isEmpty() ? id : name, NotificationManager.IMPORTANCE_HIGH);
            ch.setSound(null, null);
            ch.enableVibration(false);
            ch.setBypassDnd(true);
            ch.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);
            nm.createNotificationChannel(ch);
        }
        return id;
    }

    /** The app's plenty_notification drawable, else its icon, else Android's (as notify.rs). */
    // the name is one of the app's own resources, looked up at run time: the shell is a library and can't see the app's R
    @SuppressLint("DiscouragedApi")
    static int icon(Context c) {
        int own = c.getResources().getIdentifier("plenty_notification", "drawable", c.getPackageName());
        if (own != 0) return own;
        int app = c.getApplicationInfo().icon;
        return app != 0 ? app : android.R.drawable.ic_lock_idle_alarm;
    }
}
