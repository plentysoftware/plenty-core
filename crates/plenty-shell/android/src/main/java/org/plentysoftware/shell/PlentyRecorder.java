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
import android.content.IntentFilter;
import android.media.AudioDeviceInfo;
import android.media.AudioFocusRequest;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.media.AudioRecordingConfiguration;
import android.media.audiofx.AutomaticGainControl;
import android.media.audiofx.NoiseSuppressor;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * Sound's Java half (docs/SHELL.md "Recording and playing"; plenty_shell::audio). Playing and the encoders are Rust's
 * (AAudio, the NDK's codecs). The microphone is read here with AudioRecord, each buffer handed straight to Rust
 * through {@link #pcm}: AAudio's input preset and session (which Android's noise and volume effects and the Bluetooth
 * headset need) only came in Android 9, and the family runs on Android 8. This also keeps what only Java can: the
 * recording's foreground service with the microphone
 * type and its notification (up to three buttons, each a broadcast to {@link PlentyNotice}, so a tap reaches the
 * app's notification hook), the events Rust needs to pause (a phone call, another app taking the microphone, losing
 * audio focus, headphones unplugged), Android's noise and volume effects on the stream's session, the microphone list
 * and the Bluetooth headset as the call device. Each event reaches Rust as a word through {@link #event}. No logic.
 */
public class PlentyRecorder extends Service {
    static final String TAG = "PlentyRecorder";
    static final int NOTE = 0x504c52;
    static final String SHOW = "org.plentysoftware.shell.RECORDER_SHOW";
    static final String STOP = "org.plentysoftware.shell.RECORDER_STOP";
    /** ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE (Android 11 and newer). */
    static final int MICROPHONE = 0x80;

    private static native void event(String kind);
    private static native void pcm(short[] samples, int count);

    /**
     * The app's Rust library is loaded by NativeActivity outside the class loader's list, so `event` and `pcm` (found
     * by name) aren't seen from here until the class loader loads it too, as every other class here does.
     */
    private static void loadRust(Context c) {
        try {
            PlentyRust.load(c);
        } catch (Throwable e) {
            Log.w(TAG, "the Rust library didn't load", e);
        }
    }

    private static volatile AudioRecord mic;
    private static volatile Thread micThread;
    private static volatile boolean micPaused;

    private static volatile boolean running;
    private static final List<Object> EFFECTS = new ArrayList<>();
    private static AudioManager.AudioRecordingCallback recordingCallback;
    private static Object modeListener;
    private static AudioFocusRequest focus;
    private static BroadcastReceiver noisy;

    static void tell(String kind) {
        try {
            event(kind);
        } catch (Throwable t) {
            Log.w(TAG, "an event couldn't reach Rust", t);
        }
    }

    // ---------------------------------------------------------------- the recording service, from Rust

    /** Starts the service (or changes its notification): the JSON plenty_shell::audio::RecordingNotice makes. */
    public static void show(Context c, String json) {
        Intent i = new Intent(SHOW).setComponent(PlentyParts.find(c, PlentyRecorder.class, PlentyParts.SERVICE))
            .putExtra("notice", json);
        try {
            if (running) c.startService(i);
            else c.startForegroundService(i);
            running = true;
        } catch (Throwable t) {
            Log.w(TAG, "the recording notification couldn't be shown", t);
        }
    }

    /** The recording is over: the service and its notification go (as a command, after the last show). */
    public static void stop(Context c) {
        if (!running) return;
        running = false;
        try {
            c.startService(new Intent(STOP).setComponent(PlentyParts.find(c, PlentyRecorder.class, PlentyParts.SERVICE)));
        } catch (Throwable t) {
            try {
                c.stopService(new Intent().setComponent(PlentyParts.find(c, PlentyRecorder.class, PlentyParts.SERVICE)));
            } catch (Throwable t2) {
                Log.w(TAG, "the recording service couldn't be stopped", t2);
            }
        }
    }

    // ---------------------------------------------------------------- the microphone, from Rust

    /**
     * Opens the microphone and starts handing its sound to Rust: 16-bit at `rate` with `channels`, from `deviceId`
     * (0: the phone's choice), the call source for a Bluetooth headset (`call`), Android's effects if asked. Returns
     * "" when it's running, else what went wrong (in Android's words, for the log).
     */
    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    public static String startMic(int rate, int channels, int deviceId, boolean call, boolean noise, boolean agc, Context c) {
        loadRust(c);
        stopMic();
        if (c.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) != android.content.pm.PackageManager.PERMISSION_GRANTED) return "refused";
        int chMask = channels == 2 ? AudioFormat.CHANNEL_IN_STEREO : AudioFormat.CHANNEL_IN_MONO;
        int min = AudioRecord.getMinBufferSize(rate, chMask, AudioFormat.ENCODING_PCM_16BIT);
        if (min <= 0) return "unsupported";
        AudioRecord r;
        try {
            r = new AudioRecord(call ? MediaRecorder.AudioSource.VOICE_COMMUNICATION : MediaRecorder.AudioSource.MIC,
                rate, chMask, AudioFormat.ENCODING_PCM_16BIT, Math.max(min * 4, rate * channels * 2 / 2));
        } catch (Throwable t) {
            return "refused";
        }
        if (r.getState() != AudioRecord.STATE_INITIALIZED) {
            r.release();
            return "busy";
        }
        if (deviceId != 0) {
            AudioManager am = c.getSystemService(AudioManager.class);
            if (am != null) {
                for (AudioDeviceInfo d : am.getDevices(AudioManager.GET_DEVICES_INPUTS)) {
                    if (d.getId() == deviceId) r.setPreferredDevice(d);
                }
            }
        }
        attachEffects(r.getAudioSessionId(), noise, agc);
        try {
            r.startRecording();
        } catch (Throwable t) {
            r.release();
            releaseEffects();
            return "busy";
        }
        if (r.getRecordingState() != AudioRecord.RECORDSTATE_RECORDING) {
            r.release();
            releaseEffects();
            return "busy";
        }
        mic = r;
        micPaused = false;
        final int size = Math.max(rate / 50, 160) * channels; // 20 ms at a time
        Thread t = new Thread(() -> {
            short[] buf = new short[size];
            while (mic == r) {
                int n = r.read(buf, 0, buf.length);
                if (n > 0) {
                    try {
                        pcm(buf, n);
                    } catch (Throwable e) {
                        Log.w(TAG, "the sound couldn't reach Rust", e);
                    }
                } else if (n < 0) {
                    tell("mic-failed");
                    break;
                }
            }
        }, "PlentyRecorder.mic");
        t.setPriority(Thread.MAX_PRIORITY);
        micThread = t;
        t.start();
        return "";
    }

    /** Pauses (on) or carries on reading the microphone; paused, Android's microphone dot goes. */
    public static void pauseMic(boolean on) {
        AudioRecord r = mic;
        if (r == null || micPaused == on) return;
        try {
            if (on) r.stop();
            else r.startRecording();
            micPaused = on;
        } catch (Throwable t) {
            Log.w(TAG, "the microphone couldn't be paused or carried on", t);
        }
    }

    /** Lets go of the microphone (what was read has all reached Rust when this returns). */
    public static void stopMic() {
        AudioRecord r = mic;
        mic = null;
        if (r == null) return;
        try {
            r.stop();
        } catch (Throwable ignored) {
            // already stopped
        }
        Thread t = micThread;
        micThread = null;
        if (t != null) {
            try {
                t.join(2000);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
        }
        r.release();
        releaseEffects();
    }

    // ---------------------------------------------------------------- microphones and effects, from Rust

    /** The microphones connected now, as JSON: [{"id":…,"kind":"builtin|wired|usb|bluetooth","name":…}]. */
    public static String mics(Context c) {
        JSONArray out = new JSONArray();
        AudioManager am = c.getSystemService(AudioManager.class);
        if (am == null) return out.toString();
        for (AudioDeviceInfo d : am.getDevices(AudioManager.GET_DEVICES_INPUTS)) {
            String kind;
            switch (d.getType()) {
                case AudioDeviceInfo.TYPE_BUILTIN_MIC: kind = "builtin"; break;
                case AudioDeviceInfo.TYPE_WIRED_HEADSET: kind = "wired"; break;
                case AudioDeviceInfo.TYPE_USB_DEVICE:
                case AudioDeviceInfo.TYPE_USB_HEADSET:
                case AudioDeviceInfo.TYPE_USB_ACCESSORY: kind = "usb"; break;
                case AudioDeviceInfo.TYPE_BLUETOOTH_SCO: kind = "bluetooth"; break;
                default: continue;
            }
            try {
                CharSequence name = d.getProductName();
                out.put(new JSONObject().put("id", d.getId()).put("kind", kind)
                    .put("name", name == null ? "" : name.toString())
                    .put("channels", maxChannels(d.getChannelCounts())));
            } catch (Exception ignored) {
                // left out
            }
        }
        return out.toString();
    }

    private static int maxChannels(int[] counts) {
        int m = 0;
        if (counts != null) for (int n : counts) m = Math.max(m, n);
        return m;
    }

    /** Which of Android's effects this phone has: bit 1 noise reduction, bit 2 steady volume. */
    public static int effects() {
        int out = 0;
        try {
            if (NoiseSuppressor.isAvailable()) out |= 1;
            if (AutomaticGainControl.isAvailable()) out |= 2;
        } catch (Throwable ignored) {
            // none
        }
        return out;
    }

    /** Turns Android's effects on for a stream's session (AAudio's session id). */
    public static void attachEffects(int session, boolean noise, boolean agc) {
        releaseEffects();
        try {
            if (noise && NoiseSuppressor.isAvailable()) {
                NoiseSuppressor n = NoiseSuppressor.create(session);
                if (n != null) {
                    n.setEnabled(true);
                    EFFECTS.add(n);
                }
            }
            if (agc && AutomaticGainControl.isAvailable()) {
                AutomaticGainControl a = AutomaticGainControl.create(session);
                if (a != null) {
                    a.setEnabled(true);
                    EFFECTS.add(a);
                }
            }
        } catch (Throwable t) {
            Log.w(TAG, "an effect couldn't be turned on", t);
        }
    }

    /** Lets go of the effects. */
    public static void releaseEffects() {
        for (Object e : EFFECTS) {
            try {
                ((android.media.audiofx.AudioEffect) e).release();
            } catch (Throwable ignored) {
                // gone
            }
        }
        EFFECTS.clear();
    }

    /** A Bluetooth headset's microphone works like a call: made the call device (on), or let go (off). */
    @SuppressWarnings("deprecation")
    public static boolean bluetooth(Context c, int deviceId, boolean on) {
        AudioManager am = c.getSystemService(AudioManager.class);
        if (am == null) return false;
        try {
            if (Build.VERSION.SDK_INT >= 31) {
                if (!on) {
                    am.clearCommunicationDevice();
                    return true;
                }
                for (AudioDeviceInfo d : am.getAvailableCommunicationDevices()) {
                    if (d.getType() == AudioDeviceInfo.TYPE_BLUETOOTH_SCO) return am.setCommunicationDevice(d);
                }
                return false;
            }
            if (on) {
                am.startBluetoothSco();
                am.setBluetoothScoOn(true);
            } else {
                am.setBluetoothScoOn(false);
                am.stopBluetoothSco();
            }
            return true;
        } catch (Throwable t) {
            Log.w(TAG, "the headset couldn't be used", t);
            return false;
        }
    }

    // ---------------------------------------------------------------- events, from Rust

    /** Starts listening for what pauses a recording: a call ("call"), the microphone taken ("mic-taken"). */
    public static void watchRecording(Context c, boolean on) {
        AudioManager am = c.getSystemService(AudioManager.class);
        if (am == null) return;
        Handler h = new Handler(Looper.getMainLooper());
        h.post(() -> {
            try {
                if (on) {
                    if (recordingCallback == null) {
                        recordingCallback = new AudioManager.AudioRecordingCallback() {
                            @Override
                            public void onRecordingConfigChanged(List<AudioRecordingConfiguration> configs) {
                                for (AudioRecordingConfiguration rc : configs) {
                                    if (Build.VERSION.SDK_INT >= 29 && rc.isClientSilenced()) {
                                        tell(inCall(am) ? "call" : "mic-taken");
                                        return;
                                    }
                                }
                                tell("mic-free");
                            }
                        };
                        am.registerAudioRecordingCallback(recordingCallback, h);
                    }
                    if (Build.VERSION.SDK_INT >= 31 && modeListener == null) {
                        AudioManager.OnModeChangedListener l = mode -> tell(inCall(am) ? "call" : "call-over");
                        am.addOnModeChangedListener(c.getMainExecutor(), l);
                        modeListener = l;
                    }
                } else {
                    if (recordingCallback != null) am.unregisterAudioRecordingCallback(recordingCallback);
                    recordingCallback = null;
                    if (Build.VERSION.SDK_INT >= 31 && modeListener != null) {
                        am.removeOnModeChangedListener((AudioManager.OnModeChangedListener) modeListener);
                    }
                    modeListener = null;
                }
            } catch (Throwable t) {
                Log.w(TAG, "the recording's events couldn't be watched", t);
            }
        });
    }

    /** Whether a phone call is on now. */
    public static boolean inCall(AudioManager am) {
        int m = am.getMode();
        return m == AudioManager.MODE_IN_CALL || m == AudioManager.MODE_IN_COMMUNICATION;
    }

    /** Whether a phone call is on now (from Rust). */
    public static boolean inCallNow(Context c) {
        AudioManager am = c.getSystemService(AudioManager.class);
        return am != null && inCall(am);
    }

    /**
     * Playing: asks for audio focus (on) or gives it back (off). Losing it tells "focus-lost", getting it back
     * "focus-back"; headphones unplugged tell "noisy".
     */
    public static boolean playing(Context c, boolean on) {
        AudioManager am = c.getSystemService(AudioManager.class);
        if (am == null) return false;
        try {
            if (on) {
                if (focus == null) {
                    focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                        .setOnAudioFocusChangeListener(change -> tell(change > 0 ? "focus-back" : "focus-lost"))
                        .build();
                }
                if (noisy == null) {
                    noisy = new BroadcastReceiver() {
                        @Override
                        public void onReceive(Context context, Intent intent) {
                            tell("noisy");
                        }
                    };
                    androidx.core.content.ContextCompat.registerReceiver(c.getApplicationContext(), noisy,
                        new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
                        androidx.core.content.ContextCompat.RECEIVER_EXPORTED);
                }
                return am.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
            }
            if (focus != null) am.abandonAudioFocusRequest(focus);
            if (noisy != null) c.getApplicationContext().unregisterReceiver(noisy);
            noisy = null;
            return true;
        } catch (Throwable t) {
            Log.w(TAG, "audio focus couldn't be changed", t);
            return false;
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
        loadRust(this);
        if (intent != null && STOP.equals(intent.getAction())) {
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
            p = new JSONObject(intent == null ? "{}" : intent.getStringExtra("notice"));
        } catch (Exception e) {
            p = new JSONObject();
        }
        String channel = p.optString("channel", "recording");
        boolean quiet = p.optBoolean("quiet", false);
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null && nm.getNotificationChannel(channel) == null) {
            String name = p.optString("channelName");
            nm.createNotificationChannel(new NotificationChannel(channel, name.isEmpty() ? channel : name,
                quiet ? NotificationManager.IMPORTANCE_MIN : NotificationManager.IMPORTANCE_LOW));
        }
        Notification.Builder b = new Notification.Builder(this, channel)
            .setSmallIcon(PlentyRing.icon(this))
            .setContentTitle(p.optString("title"))
            .setContentText(p.optString("text"))
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setCategory(Notification.CATEGORY_SERVICE);
        long since = p.optLong("since", 0);
        if (since > 0) b.setWhen(since).setUsesChronometer(true).setShowWhen(true);
        JSONArray buttons = p.optJSONArray("buttons");
        for (int i = 0; buttons != null && i < Math.min(3, buttons.length()); i++) {
            JSONObject btn = buttons.optJSONObject(i);
            if (btn == null) continue;
            String id = btn.optString("id");
            Intent tap = new Intent("org.plentysoftware.shell.NOTICE." + NOTE + "." + id)
                .setComponent(PlentyParts.find(this, PlentyNotice.class, PlentyParts.RECEIVER))
                .putExtra("action", id).putExtra("note", NOTE);
            PendingIntent pi = PendingIntent.getBroadcast(this, NOTE * 8 + i, tap,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            b.addAction(new Notification.Action.Builder(null, btn.optString("words"), pi).build());
        }
        Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (open != null) {
            String place = p.optString("open");
            if (!place.isEmpty()) open.putExtra("plenty_open", place);
            b.setContentIntent(PendingIntent.getActivity(this, NOTE, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        }
        try {
            if (Build.VERSION.SDK_INT >= 30) startForeground(NOTE, b.build(), android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE);
            else startForeground(NOTE, b.build());
        } catch (Throwable t) {
            Log.w(TAG, "the recording couldn't go to the foreground", t);
            tell("no-foreground");
        }
        return START_NOT_STICKY;
    }

    @Override
    public void onTaskRemoved(Intent rootIntent) {
        // the app swiped away mid-recording: Rust saves what's there
        tell("closing");
        super.onTaskRemoved(rootIntent);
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
