package org.plentysoftware.shell;

import android.content.Context;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.speech.tts.Voice;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.Locale;
import java.util.Set;

/**
 * While a call rings, and only then (Plenty Core 0.35.3, Plenty Talk's T14 and T15). The in-call service
 * (PlentyInCall) says which call rings each time anything changes; once none rings (answered, declined, ended, or
 * silenced), everything here stops: the sensors are let go, the ring's volume goes back, and any reading stops.
 *
 * Turning the phone face down silences the ring (as Android's own dialers do): face up first, then face down for most
 * of a second. Pocket mode makes it ring louder in a pocket or bag: the proximity sensor covered for a second while
 * the phone isn't lying face down (a phone face down on a table covers it too) raises the ring's volume to the top,
 * only when the phone rings out loud (never from silent or vibrate), and puts it back when the ringing stops unless
 * the person changed it meanwhile. The app turns each on with plenty_shell::telecom::ringing_moves.
 *
 * Reading aloud over the ring (plenty_shell::speech::speak_over_ring, Talk's announce the caller): the reading goes on
 * the ring's stream, with no notification and no Stop reading button, asks Android to duck the ringtone, and stops
 * when the call stops ringing. No logic here: Rust says what, when and in which words.
 */
public final class PlentyRinging {
    private PlentyRinging() {}

    static final String TAG = "PlentyRinging";
    private static final Handler main = new Handler(Looper.getMainLooper());

    private static volatile boolean faceDownSilences;
    private static volatile boolean pocketLouder;
    /** The ringing call's id, or null (set on Android's main thread). */
    private static volatile String ringId;
    private static boolean silencedNow;
    /** The app's context, held weakly (never a screen's: always the application's, given by the in-call service). */
    private static java.lang.ref.WeakReference<Context> app = new java.lang.ref.WeakReference<>(null);

    private static SensorManager sensors;
    private static SensorEventListener watcher;
    /** The ring's volume before pocket mode raised it, and what it raised it to (-1: not raised). */
    private static int ringBefore = -1;
    private static int raisedTo = -1;

    private static final AudioAttributes RING_SPEECH = new AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_NOTIFICATION_RINGTONE).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build();
    private static TextToSpeech tts;
    private static AudioFocusRequest focus;
    private static volatile boolean speaking;

    // ---------------------------------------------------------------- from Rust

    /** Turning face down silences the ring; pocket mode rings louder (each off until the app turns it on). */
    public static void moves(boolean faceDown, boolean pocket) {
        faceDownSilences = faceDown;
        pocketLouder = pocket;
        main.post(PlentyRinging::watch);
    }

    /** Reads `json` (plenty_shell::speech::Reading) over the ringing call's ring; false when no call rings. */
    public static boolean speak(Context c, String json) {
        if (ringId == null) return false;
        final Context a = c.getApplicationContext();
        main.post(() -> startReading(a, json));
        return true;
    }

    /** Whether it's reading over the ring now. */
    static boolean isSpeaking() {
        return speaking;
    }

    /** Stops reading over the ring (speech::stop stops both readings). */
    static void stopReading() {
        main.post(() -> endReading(true));
    }

    // ---------------------------------------------------------------- from the in-call service (main thread)

    /** The call ringing now (null: none) and whether its ring was silenced. */
    static void update(Context c, String id, boolean silenced) {
        if (id == null || !id.equals(ringId)) stopAll();
        ringId = id;
        silencedNow = silenced;
        if (id == null) return;
        app = new java.lang.ref.WeakReference<>(c.getApplicationContext());
        if (silenced) lowerBack();
        watch();
    }

    private static void stopAll() {
        unwatch();
        lowerBack();
        endReading(true);
        ringId = null;
        silencedNow = false;
    }

    // ---------------------------------------------------------------- face down and pocket

    private static void watch() {
        Context a = app.get();
        boolean wanted = ringId != null && !silencedNow && a != null && (faceDownSilences || pocketLouder);
        if (!wanted) {
            unwatch();
            if (!pocketLouder) lowerBack();
            return;
        }
        if (watcher != null) return;
        SensorManager m = a.getSystemService(SensorManager.class);
        Sensor accel = m == null ? null : m.getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
        if (accel == null) return;
        final Sensor near = m.getDefaultSensor(Sensor.TYPE_PROXIMITY);
        final String id = ringId;
        SensorEventListener l = new SensorEventListener() {
            float z = 9.8f;
            boolean faceUpSeen, flipped, covered;
            long downSince, coveredSince;

            @Override
            public void onSensorChanged(SensorEvent e) {
                long now = SystemClock.elapsedRealtime();
                if (e.sensor.getType() == Sensor.TYPE_PROXIMITY) {
                    covered = e.values.length > 0 && e.values[0] < Math.min(e.sensor.getMaximumRange(), 5f);
                    coveredSince = covered ? (coveredSince == 0 ? now : coveredSince) : 0;
                    return;
                }
                if (e.values.length < 3) return;
                z = e.values[2];
                if (faceDownSilences && !flipped) {
                    if (z > -3f) {
                        faceUpSeen = true;
                        downSince = 0;
                    } else if (faceUpSeen && z <= -8.5f) {
                        if (downSince == 0) downSince = now;
                        else if (now - downSince > 800) {
                            flipped = true;
                            PlentyInCall.act(id, "silence", "");
                            return;
                        }
                    }
                }
                if (pocketLouder && covered && z > -7f && now - coveredSince >= 1000) louder();
            }

            @Override
            public void onAccuracyChanged(Sensor sensor, int accuracy) {}
        };
        if (!m.registerListener(l, accel, SensorManager.SENSOR_DELAY_UI, main)) return;
        if (near != null) m.registerListener(l, near, SensorManager.SENSOR_DELAY_UI, main);
        sensors = m;
        watcher = l;
    }

    private static void unwatch() {
        if (sensors != null && watcher != null) sensors.unregisterListener(watcher);
        sensors = null;
        watcher = null;
    }

    private static void louder() {
        Context a = app.get();
        if (raisedTo >= 0 || a == null) return;
        AudioManager am = a.getSystemService(AudioManager.class);
        if (am == null || am.getRingerMode() != AudioManager.RINGER_MODE_NORMAL) return;
        int now = am.getStreamVolume(AudioManager.STREAM_RING), most = am.getStreamMaxVolume(AudioManager.STREAM_RING);
        if (now <= 0 || now >= most) return;
        try {
            am.setStreamVolume(AudioManager.STREAM_RING, most, 0);
            ringBefore = now;
            raisedTo = most;
        } catch (SecurityException e) {
            // Do Not Disturb keeps the ring's volume: it rings as it was
        }
    }

    private static void lowerBack() {
        Context a = app.get();
        if (raisedTo < 0 || a == null) return;
        AudioManager am = a.getSystemService(AudioManager.class);
        try {
            if (am != null && am.getStreamVolume(AudioManager.STREAM_RING) == raisedTo) {
                am.setStreamVolume(AudioManager.STREAM_RING, ringBefore, 0);
            }
        } catch (SecurityException e) {
            Log.w(TAG, "the ring's volume couldn't go back");
        }
        ringBefore = -1;
        raisedTo = -1;
    }

    // ---------------------------------------------------------------- reading over the ring

    private static void startReading(Context a, String json) {
        if (ringId == null) return;
        endReading(false);
        final JSONObject r;
        try {
            r = new JSONObject(json == null ? "" : json);
        } catch (Exception e) {
            return;
        }
        speaking = true;
        final TextToSpeech[] made = new TextToSpeech[1];
        made[0] = new TextToSpeech(a, status -> {
            if (tts != made[0]) return;
            if (status != TextToSpeech.SUCCESS || ringId == null) endReading(true);
            else read(a, r);
        });
        tts = made[0];
    }

    private static void read(Context a, JSONObject r) {
        TextToSpeech t = tts;
        if (t == null) return;
        t.setAudioAttributes(RING_SPEECH);
        String wanted = r.optString("voice");
        Voice voice = null;
        try {
            Set<Voice> all = t.getVoices();
            if (all != null && !wanted.isEmpty()) {
                for (Voice v : all) if (v.getName().equals(wanted)) voice = v;
            }
        } catch (Exception ignored) {
            // the engine's own choice
        }
        if (voice != null) t.setVoice(voice);
        else t.setLanguage(Locale.getDefault());
        t.setSpeechRate((float) Math.max(0.5, Math.min(2.0, r.optDouble("speed", 1.0))));
        t.setOnUtteranceProgressListener(new UtteranceProgressListener() {
            @Override
            public void onStart(String id) {}

            @Override
            public void onDone(String id) {
                if ("last".equals(id)) main.post(() -> { if (tts == t) endReading(true); });
            }

            @Override
            @Deprecated
            public void onError(String id) {
                if ("last".equals(id)) main.post(() -> { if (tts == t) endReading(true); });
            }
        });
        JSONArray lines = r.optJSONArray("lines");
        int n = lines == null ? 0 : lines.length();
        if (n == 0) {
            endReading(true);
            return;
        }
        // the ringtone ducked while it reads, where Android lets it (a ringing call may keep the sound to itself)
        AudioManager am = a.getSystemService(AudioManager.class);
        if (am != null) {
            focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
                .setAudioAttributes(RING_SPEECH).build();
            if (am.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
                Log.i(TAG, "Android kept the ring's sound: reading over it without ducking");
            }
        }
        int pause = Math.max(0, Math.min(5000, r.optInt("pause_ms", 350)));
        for (int i = 0; i < n; i++) {
            t.speak(lines.optString(i), TextToSpeech.QUEUE_ADD, null, i == n - 1 ? "last" : "l" + i);
            if (i < n - 1 && pause > 0) t.playSilentUtterance(pause, TextToSpeech.QUEUE_ADD, "p" + i);
        }
    }

    private static void endReading(boolean tell) {
        boolean was = speaking;
        speaking = false;
        if (tts != null) {
            tts.stop();
            tts.shutdown();
            tts = null;
        }
        Context a = app.get();
        if (focus != null && a != null) {
            AudioManager am = a.getSystemService(AudioManager.class);
            if (am != null) am.abandonAudioFocusRequest(focus);
        }
        focus = null;
        if (tell && was && a != null) PlentyAlarm.tell(a, "spoken", "", 0);
    }
}
