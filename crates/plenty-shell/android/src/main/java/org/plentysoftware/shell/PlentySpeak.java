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
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.speech.tts.Voice;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.Locale;
import java.util.Set;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/**
 * Reading aloud (docs/SHELL.md "Speech"): Android's text-to-speech in a foreground service (media playback) with a
 * quiet "Stop reading" notification, so it carries on with the app's screen closed. Rust hands the lines, the voice's
 * name and the speed (plenty_shell::speech::Reading); when it's done or stopped the app's Rust hears "spoken". Also
 * lists the phone's voices. No logic here.
 */
public class PlentySpeak extends Service {
    static final String TAG = "PlentySpeak";
    static final int NOTE = 0x504c53;
    static final String SPEAK = "org.plentysoftware.shell.SPEAK";
    static final String STOP = "org.plentysoftware.shell.SPEAK_STOP";

    private static volatile PlentySpeak running;
    private static volatile boolean speaking;

    private final Handler handler = new Handler(Looper.getMainLooper());
    private TextToSpeech tts;
    private JSONObject reading;
    private boolean ready;

    // ---------------------------------------------------------------- from Rust

    public static void speak(Context c, String json) {
        Intent i = new Intent(SPEAK).setComponent(PlentyParts.find(c, PlentySpeak.class, PlentyParts.SERVICE))
            .putExtra("reading", json);
        try {
            c.startForegroundService(i);
        } catch (Throwable t) {
            Log.w(TAG, "reading aloud couldn't start", t);
        }
    }

    public static void stopReading(Context c) {
        // and a reading over a ringing call's ring (PlentyRinging, Plenty Core 0.35.3)
        PlentyRinging.stopReading();
        final PlentySpeak s = running;
        if (s != null) new Handler(Looper.getMainLooper()).post(() -> s.finish(true));
    }

    public static boolean isSpeaking() {
        return speaking || PlentyRinging.isSpeaking();
    }

    /** The phone's voices as a JSON list (plenty_shell::speech::Voice); waits up to five seconds for the engine. */
    public static String voices(Context c) {
        if (Looper.myLooper() == Looper.getMainLooper()) return "[]";
        final CountDownLatch started = new CountDownLatch(1);
        final TextToSpeech[] engine = new TextToSpeech[1];
        final boolean[] ok = {false};
        new Handler(Looper.getMainLooper()).post(() -> engine[0] = new TextToSpeech(c.getApplicationContext(), status -> {
            ok[0] = status == TextToSpeech.SUCCESS;
            started.countDown();
        }));
        JSONArray out = new JSONArray();
        try {
            if (started.await(5, TimeUnit.SECONDS) && ok[0] && engine[0] != null) {
                Set<Voice> all = engine[0].getVoices();
                if (all != null) {
                    for (Voice v : all) {
                        out.put(new JSONObject()
                            .put("name", v.getName())
                            .put("locale", v.getLocale().toLanguageTag())
                            .put("network", v.isNetworkConnectionRequired())
                            .put("installed", !v.getFeatures().contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED))
                            .put("quality", v.getQuality()));
                    }
                }
            }
        } catch (Exception e) {
            Log.w(TAG, "the voices couldn't be listed", e);
        } finally {
            final TextToSpeech t = engine[0];
            if (t != null) new Handler(Looper.getMainLooper()).post(t::shutdown);
        }
        return out.toString();
    }

    // ---------------------------------------------------------------- the service

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && STOP.equals(intent.getAction())) {
            finish(true);
            return START_NOT_STICKY;
        }
        JSONObject r;
        try {
            r = new JSONObject(intent == null ? "" : intent.getStringExtra("reading"));
        } catch (Exception e) {
            r = new JSONObject();
        }
        running = this;
        foreground(r);
        if (tts != null) tts.stop();
        reading = r;
        speaking = true;
        if (tts == null) {
            tts = new TextToSpeech(getApplicationContext(), status -> {
                ready = status == TextToSpeech.SUCCESS;
                if (!ready) finish(true);
                else read();
            });
        } else if (ready) {
            read();
        }
        return START_NOT_STICKY;
    }

    // the <service> and its foregroundServiceType are in each app's own manifest, which the library's Lint can't see
    @SuppressLint("ForegroundServiceType")
    private void foreground(JSONObject r) {
        String channel = r.optString("channel", "readout");
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null && nm.getNotificationChannel(channel) == null) {
            String name = r.optString("title");
            nm.createNotificationChannel(new NotificationChannel(channel, name.isEmpty() ? channel : name,
                NotificationManager.IMPORTANCE_LOW));
        }
        Intent stop = new Intent(STOP).setComponent(PlentyParts.find(this, PlentySpeak.class, PlentyParts.SERVICE));
        PendingIntent pi = PendingIntent.getService(this, 20, stop,
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification n = new Notification.Builder(this, channel)
            .setSmallIcon(PlentyRing.icon(this))
            .setContentTitle(r.optString("title"))
            .setOngoing(true)
            .addAction(new Notification.Action.Builder(null, r.optString("stop", "Stop"), pi).build())
            .build();
        try {
            if (Build.VERSION.SDK_INT >= 29) startForeground(NOTE, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
            else startForeground(NOTE, n);
        } catch (Throwable t) {
            Log.w(TAG, "reading aloud couldn't be shown", t);
        }
    }

    private void read() {
        JSONObject r = reading;
        if (r == null || tts == null) return;
        String wanted = r.optString("voice");
        Voice voice = null;
        try {
            Set<Voice> all = tts.getVoices();
            if (all != null && !wanted.isEmpty()) {
                for (Voice v : all) if (v.getName().equals(wanted)) voice = v;
            }
        } catch (Exception ignored) {
            // the engine's own choice
        }
        if (voice != null) tts.setVoice(voice);
        else tts.setLanguage(Locale.getDefault());
        tts.setSpeechRate((float) Math.max(0.5, Math.min(2.0, r.optDouble("speed", 1.0))));
        tts.setOnUtteranceProgressListener(new UtteranceProgressListener() {
            @Override
            public void onStart(String id) {}

            @Override
            public void onDone(String id) {
                if ("last".equals(id)) handler.post(() -> finish(true));
            }

            @Override
            @Deprecated
            public void onError(String id) {
                if ("last".equals(id)) handler.post(() -> finish(true));
            }
        });
        JSONArray lines = r.optJSONArray("lines");
        int n = lines == null ? 0 : lines.length();
        if (n == 0) {
            finish(true);
            return;
        }
        int pause = Math.max(0, Math.min(5000, r.optInt("pause_ms", 350)));
        for (int i = 0; i < n; i++) {
            tts.speak(lines.optString(i), TextToSpeech.QUEUE_ADD, null, i == n - 1 ? "last" : "l" + i);
            if (i < n - 1 && pause > 0) tts.playSilentUtterance(pause, TextToSpeech.QUEUE_ADD, "p" + i);
        }
    }

    void finish(boolean tell) {
        boolean was = speaking;
        speaking = false;
        if (tts != null) {
            tts.stop();
            tts.shutdown();
            tts = null;
        }
        ready = false;
        try {
            stopForeground(STOP_FOREGROUND_REMOVE);
        } catch (Throwable ignored) {
            // already gone
        }
        stopSelf();
        if (running == this) running = null;
        if (tell && was) PlentyAlarm.tell(this, "spoken", "", 0);
    }

    @Override
    public void onDestroy() {
        if (tts != null) {
            tts.shutdown();
            tts = null;
        }
        speaking = false;
        if (running == this) running = null;
        super.onDestroy();
    }
}
