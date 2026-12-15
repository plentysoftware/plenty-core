package org.plentysoftware.shell;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.ContentUris;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ResolveInfo;
import android.content.pm.ServiceInfo;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.media.AudioAttributes;
import android.media.AudioDeviceInfo;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaDescription;
import android.media.MediaMetadata;
import android.media.browse.MediaBrowser;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.MediaStore;
import android.service.media.MediaBrowserService;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * What's playing, for the phone: Android's own MediaSession (the lock screen, the notification, Bluetooth and
 * headset buttons, watches, Android Auto) and MediaBrowserService (Android Auto's browsing and "Hey Google, play …"),
 * in one foreground service of type mediaPlayback. It also asks for audio focus, hears headphones unplugged, and reads
 * Android's media library for songs on this phone. No logic: every button and every browse goes to the app's Rust
 * (PlentyMedia.event), and the app hands back what to show (update). An app can subclass it under an older name, so
 * Android Auto and Bluetooth keep finding the same service.
 */
public class PlentyMedia extends MediaBrowserService {
    private static native String event(Context context, String kind, String arg, long n);

    /** Media3's channel id, so a person's choice for the old app's notification carries over. */
    public static final String CHANNEL = "default_channel_id";
    private static final int NOTE = 1001;
    private static final String ACTION = "org.plentysoftware.shell.MEDIA";

    private static PlentyMedia running;
    private static JSONObject state = new JSONObject();
    private static Bitmap art;

    private MediaSession session;
    private AudioManager audio;
    private AudioFocusRequest focus;
    private boolean noisyOn;
    private final BroadcastReceiver noisy = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) { send(c, "noisy", "", 0); }
    };

    static String send(Context c, String kind, String arg, long n) {
        try {
            PlentyRust.load(c);
            return event(c.getApplicationContext(), kind, arg == null ? "" : arg, n);
        } catch (Throwable t) {
            return null;
        }
    }

    // ------------------------------------------------------------------ called by Rust

    /** What's playing now (JSON: id, title, artist, album, from, durationMs, positionMs, playing, canNext,
     *  canPrevious, shuffle, repeat, queue [titles], queueAt, output), with its cover (or null). Starts the service
     *  the first time something plays. */
    public static void update(Context c, String json, byte[] cover) {
        try {
            state = new JSONObject(json);
        } catch (Exception e) {
            return;
        }
        if (cover != null) art = BitmapFactory.decodeByteArray(cover, 0, cover.length);
        else if (state.optBoolean("noArt")) art = null;
        PlentyMedia s = running;
        if (s != null) {
            s.apply();
        } else if (state.optBoolean("playing")) {
            ComponentName me = component(c);
            if (me == null) return;
            Intent i = new Intent().setComponent(me);
            try {
                if (Build.VERSION.SDK_INT >= 26) c.startForegroundService(i); else c.startService(i);
            } catch (Exception ignored) {
                // Android refuses a start from the background on some phones: the next play from the app starts it
            }
        }
    }

    /** Stops the service and takes the notification away (the queue ended, or the app stops). */
    public static void stop(Context c) {
        PlentyMedia s = running;
        if (s != null) s.stopSelf();
    }

    /** This app's own media service (PlentyMedia or its subclass, found by its MediaBrowserService filter). */
    private static ComponentName component(Context c) {
        Intent i = new Intent("android.media.browse.MediaBrowserService").setPackage(c.getPackageName());
        List<ResolveInfo> r = c.getPackageManager().queryIntentServices(i, 0);
        if (r == null || r.isEmpty()) return null;
        ServiceInfo s = r.get(0).serviceInfo;
        return new ComponentName(s.packageName, s.name);
    }

    /** What's playing out of the phone: "This phone", "Headphones", "USB audio", or a Bluetooth device's name. */
    public static String output(Context c) {
        AudioManager am = (AudioManager) c.getSystemService(Context.AUDIO_SERVICE);
        if (am == null) return "This phone";
        String found = "This phone";
        for (AudioDeviceInfo d : am.getDevices(AudioManager.GET_DEVICES_OUTPUTS)) {
            switch (d.getType()) {
                case AudioDeviceInfo.TYPE_BLUETOOTH_A2DP:
                    CharSequence n = d.getProductName();
                    return n == null || n.length() == 0 ? "Bluetooth" : n.toString();
                case AudioDeviceInfo.TYPE_WIRED_HEADPHONES:
                case AudioDeviceInfo.TYPE_WIRED_HEADSET:
                case AudioDeviceInfo.TYPE_USB_HEADSET:
                    found = "Headphones";
                    break;
                case AudioDeviceInfo.TYPE_USB_DEVICE:
                    if (found.equals("This phone")) found = "USB audio";
                    break;
                default:
                    break;
            }
        }
        return found;
    }

    /** The songs in Android's media library (needs Music and audio): JSON, one object a song. */
    public static String songs(Context c) {
        JSONArray out = new JSONArray();
        String[] cols = {
            MediaStore.Audio.Media._ID, MediaStore.Audio.Media.TITLE, MediaStore.Audio.Media.ARTIST,
            MediaStore.Audio.Media.ALBUM, MediaStore.Audio.Media.ALBUM_ID, MediaStore.Audio.Media.ARTIST_ID,
            MediaStore.Audio.Media.DURATION, MediaStore.Audio.Media.TRACK, MediaStore.Audio.Media.YEAR,
            MediaStore.Audio.Media.DATE_ADDED, MediaStore.Audio.Media.MIME_TYPE, MediaStore.Audio.Media.DISPLAY_NAME,
        };
        try (Cursor cur = c.getContentResolver().query(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, cols,
                MediaStore.Audio.Media.IS_MUSIC + " != 0", null, null)) {
            if (cur == null) return out.toString();
            while (cur.moveToNext()) {
                JSONObject o = new JSONObject();
                long id = cur.getLong(0);
                o.put("id", Long.toString(id));
                o.put("title", nz(cur.getString(1)));
                o.put("artist", nz(cur.getString(2)));
                o.put("album", nz(cur.getString(3)));
                o.put("albumId", Long.toString(cur.getLong(4)));
                o.put("artistId", Long.toString(cur.getLong(5)));
                o.put("durationMs", cur.getLong(6));
                o.put("track", cur.getInt(7) % 1000);
                o.put("disc", cur.getInt(7) / 1000);
                o.put("year", cur.getInt(8));
                o.put("added", cur.getLong(9) * 1000);
                o.put("mime", nz(cur.getString(10)));
                o.put("name", nz(cur.getString(11)));
                o.put("uri", ContentUris.withAppendedId(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, id).toString());
                out.put(o);
            }
        } catch (Exception e) {
            // not allowed yet, or no media library: none
        }
        return out.toString();
    }

    private static String nz(String s) {
        return s == null || s.equals(MediaStore.UNKNOWN_STRING) ? "" : s;
    }

    // ------------------------------------------------------------------ the service

    @Override
    public void onCreate() {
        super.onCreate();
        running = this;
        audio = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
        session = new MediaSession(this, "Plenty");
        session.setCallback(new MediaSession.Callback() {
            @Override public void onPlay() { send(PlentyMedia.this, "play", "", 0); }
            @Override public void onPause() { send(PlentyMedia.this, "pause", "", 0); }
            @Override public void onStop() { send(PlentyMedia.this, "stop", "", 0); }
            @Override public void onSkipToNext() { send(PlentyMedia.this, "next", "", 0); }
            @Override public void onSkipToPrevious() { send(PlentyMedia.this, "previous", "", 0); }
            @Override public void onSeekTo(long pos) { send(PlentyMedia.this, "seek", "", pos); }
            @Override public void onSkipToQueueItem(long id) { send(PlentyMedia.this, "skip_to", "", id); }
            @Override public void onPlayFromMediaId(String id, Bundle extras) { send(PlentyMedia.this, "play_id", id, 0); }
            @Override public void onPlayFromSearch(String query, Bundle extras) { send(PlentyMedia.this, "search", query, 0); }
        });
        session.setFlags(MediaSession.FLAG_HANDLES_MEDIA_BUTTONS | MediaSession.FLAG_HANDLES_TRANSPORT_CONTROLS);
        // headphones' and the car's buttons still reach the app after Android has closed it: the button starts this
        // service again (onStartCommand hands the key to the session)
        Intent mb = new Intent(Intent.ACTION_MEDIA_BUTTON).setComponent(new ComponentName(this, getClass()));
        int mbFlags = PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT;
        session.setMediaButtonReceiver(Build.VERSION.SDK_INT >= 26
            ? PendingIntent.getForegroundService(this, 1, mb, mbFlags)
            : PendingIntent.getService(this, 1, mb, mbFlags));
        Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (open != null) {
            open.putExtra("org.plentysoftware.open", "now_playing");
            session.setSessionActivity(PendingIntent.getActivity(this, 0, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        }
        setSessionToken(session.getSessionToken());
        NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        if (nm != null && Build.VERSION.SDK_INT >= 26 && nm.getNotificationChannel(CHANNEL) == null) {
            NotificationChannel ch = new NotificationChannel(CHANNEL, "What's playing", NotificationManager.IMPORTANCE_LOW);
            ch.setShowBadge(false);
            nm.createNotificationChannel(ch);
        }
        send(this, "service", "started", 0);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        // the foreground notification at once (Android allows five seconds)
        apply();
        if (intent != null && ACTION.equals(intent.getAction())) {
            send(this, intent.getStringExtra("kind"), "", 0);
        } else if (intent != null && Intent.ACTION_MEDIA_BUTTON.equals(intent.getAction()) && session != null) {
            android.view.KeyEvent key = intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT);
            // the app was closed: the queue comes back from its file first (Rust hears "service started"), then the key
            // is acted on, or the first button press after Android closed the app would be lost. (The session has no
            // playback state yet, so its own key handling would ignore the key: it goes to Rust as the callbacks would.)
            if (key != null && key.getAction() == android.view.KeyEvent.ACTION_DOWN) {
                final String kind;
                switch (key.getKeyCode()) {
                    case android.view.KeyEvent.KEYCODE_MEDIA_PLAY:
                    case android.view.KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE:
                    case android.view.KeyEvent.KEYCODE_HEADSETHOOK: kind = "play"; break;
                    case android.view.KeyEvent.KEYCODE_MEDIA_PAUSE: kind = "pause"; break;
                    case android.view.KeyEvent.KEYCODE_MEDIA_NEXT: kind = "next"; break;
                    case android.view.KeyEvent.KEYCODE_MEDIA_PREVIOUS: kind = "previous"; break;
                    case android.view.KeyEvent.KEYCODE_MEDIA_STOP: kind = "stop"; break;
                    default: kind = null;
                }
                if (kind != null) {
                    new android.os.Handler(android.os.Looper.getMainLooper()).postDelayed(
                        () -> send(PlentyMedia.this, kind, "", 0), 2000);
                }
            }
        }
        return START_NOT_STICKY;
    }

    @Override
    public void onTaskRemoved(Intent rootIntent) {
        if (!state.optBoolean("playing")) stopSelf();
    }

    @Override
    public void onDestroy() {
        running = null;
        dropFocus();
        noisy(false);
        if (session != null) session.release();
        if (Build.VERSION.SDK_INT >= 24) stopForeground(STOP_FOREGROUND_REMOVE); else stopForeground(true);
        send(this, "service", "stopped", 0);
        super.onDestroy();
    }

    private void apply() {
        boolean playing = state.optBoolean("playing");
        MediaMetadata.Builder m = new MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_MEDIA_ID, state.optString("id"))
            .putString(MediaMetadata.METADATA_KEY_TITLE, state.optString("title"))
            .putString(MediaMetadata.METADATA_KEY_ARTIST, state.optString("artist"))
            .putString(MediaMetadata.METADATA_KEY_ALBUM, state.optString("album"))
            .putLong(MediaMetadata.METADATA_KEY_DURATION, state.optLong("durationMs"));
        if (art != null) m.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, art);
        session.setMetadata(m.build());
        long actions = PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
            | PlaybackState.ACTION_SEEK_TO | PlaybackState.ACTION_STOP | PlaybackState.ACTION_PLAY_FROM_MEDIA_ID
            | PlaybackState.ACTION_PLAY_FROM_SEARCH | PlaybackState.ACTION_SKIP_TO_QUEUE_ITEM;
        if (state.optBoolean("canNext")) actions |= PlaybackState.ACTION_SKIP_TO_NEXT;
        if (state.optBoolean("canPrevious", true)) actions |= PlaybackState.ACTION_SKIP_TO_PREVIOUS;
        session.setPlaybackState(new PlaybackState.Builder()
            .setActions(actions)
            .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED,
                state.optLong("positionMs"), playing ? 1f : 0f)
            .setActiveQueueItemId(state.optLong("queueAt"))
            .build());
        JSONArray q = state.optJSONArray("queue");
        if (q != null) {
            List<MediaSession.QueueItem> items = new ArrayList<>();
            for (int i = 0; i < q.length() && i < 200; i++) {
                MediaDescription d = new MediaDescription.Builder().setMediaId(Integer.toString(i)).setTitle(q.optString(i)).build();
                items.add(new MediaSession.QueueItem(d, i));
            }
            session.setQueue(items);
            session.setQueueTitle(state.optString("from"));
        }
        session.setActive(true);
        if (playing) {
            askFocus();
            noisy(true);
        } else {
            noisy(false);
        }
        Notification n = notification(playing);
        if (playing) {
            if (Build.VERSION.SDK_INT >= 29) startForeground(NOTE, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
            else startForeground(NOTE, n);
        } else {
            // paused: the notification stays, but Android may close the service
            if (Build.VERSION.SDK_INT >= 24) stopForeground(STOP_FOREGROUND_DETACH); else stopForeground(false);
            NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm != null) nm.notify(NOTE, n);
        }
    }

    private PendingIntent button(String kind, int code) {
        Intent i = new Intent(this, getClass()).setAction(ACTION).putExtra("kind", kind);
        return PendingIntent.getService(this, code, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private Notification notification(boolean playing) {
        Notification.Builder b = Build.VERSION.SDK_INT >= 26 ? new Notification.Builder(this, CHANNEL) : new Notification.Builder(this);
        int icon = getResources().getIdentifier("plenty_notification", "drawable", getPackageName());
        b.setSmallIcon(icon != 0 ? icon : android.R.drawable.ic_media_play)
            .setContentTitle(state.optString("title"))
            .setContentText(state.optString("artist"))
            .setLargeIcon(art)
            .setContentIntent(session.getController().getSessionActivity())
            .setDeleteIntent(button("stop", 4))
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setOngoing(playing)
            .addAction(new Notification.Action.Builder(android.R.drawable.ic_media_previous, "Previous", button("previous", 1)).build())
            .addAction(playing
                ? new Notification.Action.Builder(android.R.drawable.ic_media_pause, "Pause", button("pause", 2)).build()
                : new Notification.Action.Builder(android.R.drawable.ic_media_play, "Play", button("play", 2)).build())
            .addAction(new Notification.Action.Builder(android.R.drawable.ic_media_next, "Next", button("next", 3)).build())
            .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken()).setShowActionsInCompactView(0, 1, 2));
        return b.build();
    }

    private final AudioManager.OnAudioFocusChangeListener focusChange = change -> {
        switch (change) {
            case AudioManager.AUDIOFOCUS_LOSS: send(this, "focus", "loss", 0); break;
            case AudioManager.AUDIOFOCUS_LOSS_TRANSIENT: send(this, "focus", "pause", 0); break;
            case AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK: send(this, "focus", "duck", 0); break;
            case AudioManager.AUDIOFOCUS_GAIN: send(this, "focus", "gain", 0); break;
            default: break;
        }
    };

    private void askFocus() {
        if (audio == null || focus != null) return;
        AudioAttributes attrs = new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build();
        if (Build.VERSION.SDK_INT >= 26) {
            focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(attrs)
                .setOnAudioFocusChangeListener(focusChange).setWillPauseWhenDucked(false).build();
            audio.requestAudioFocus(focus);
        }
    }

    private void dropFocus() {
        if (audio != null && focus != null && Build.VERSION.SDK_INT >= 26) audio.abandonAudioFocusRequest(focus);
        focus = null;
    }

    private void noisy(boolean on) {
        if (on == noisyOn) return;
        noisyOn = on;
        try {
            if (on) registerReceiver(noisy, new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY));
            else unregisterReceiver(noisy);
        } catch (Exception ignored) {
            // already gone
        }
    }

    // ------------------------------------------------------------------ Android Auto's browsing

    @Override
    public BrowserRoot onGetRoot(String clientPackageName, int clientUid, Bundle rootHints) {
        Bundle extras = new Bundle();
        // grid for albums and artists, list for songs (Android Auto's own hints)
        extras.putBoolean("android.media.browse.CONTENT_STYLE_SUPPORTED", true);
        extras.putInt("android.media.browse.CONTENT_STYLE_BROWSABLE_HINT", 1);
        extras.putInt("android.media.browse.CONTENT_STYLE_PLAYABLE_HINT", 1);
        extras.putBoolean("android.media.browse.SEARCH_SUPPORTED", true);
        return new BrowserRoot("root", extras);
    }

    @Override
    public void onLoadChildren(String parentId, Result<List<MediaBrowser.MediaItem>> result) {
        result.sendResult(items(send(this, "browse", parentId, 0)));
    }

    /** JSON from Rust ([{id, title, sub, art, playable, browsable, grid}]) as Android's items. */
    private static List<MediaBrowser.MediaItem> items(String json) {
        List<MediaBrowser.MediaItem> out = new ArrayList<>();
        if (json == null) return out;
        try {
            JSONArray a = new JSONArray(json);
            for (int i = 0; i < a.length(); i++) {
                JSONObject o = a.getJSONObject(i);
                MediaDescription.Builder d = new MediaDescription.Builder()
                    .setMediaId(o.optString("id")).setTitle(o.optString("title"));
                if (!o.optString("sub").isEmpty()) d.setSubtitle(o.optString("sub"));
                if (!o.optString("art").isEmpty()) d.setIconUri(Uri.parse(o.optString("art")));
                if (o.optBoolean("grid")) {
                    Bundle e = new Bundle();
                    e.putInt("android.media.browse.CONTENT_STYLE_SINGLE_ITEM_HINT", 2);
                    d.setExtras(e);
                }
                int flags = (o.optBoolean("playable") ? MediaBrowser.MediaItem.FLAG_PLAYABLE : 0)
                    | (o.optBoolean("browsable") ? MediaBrowser.MediaItem.FLAG_BROWSABLE : 0);
                out.add(new MediaBrowser.MediaItem(d.build(), flags));
            }
        } catch (Exception ignored) {
            // nothing to show
        }
        return out;
    }

    /** Bluetooth devices connecting and going (car mode, Play when headphones connect): the app subclasses this
     *  under its old receiver name and declares it with ACL_CONNECTED and ACL_DISCONNECTED. */
    public static class Bluetooth extends BroadcastReceiver {
        @Override
        public void onReceive(Context c, Intent i) {
            android.bluetooth.BluetoothDevice d = i.getParcelableExtra(android.bluetooth.BluetoothDevice.EXTRA_DEVICE);
            if (d == null) return;
            String name = "";
            boolean car = false;
            try {
                name = d.getName() == null ? "" : d.getName();
                android.bluetooth.BluetoothClass k = d.getBluetoothClass();
                car = k != null && (k.getDeviceClass() == android.bluetooth.BluetoothClass.Device.AUDIO_VIDEO_CAR_AUDIO
                    || k.getDeviceClass() == android.bluetooth.BluetoothClass.Device.AUDIO_VIDEO_HANDSFREE);
            } catch (SecurityException e) {
                // Nearby devices not allowed: the name stays unknown
            }
            boolean on = "android.bluetooth.device.action.ACL_CONNECTED".equals(i.getAction());
            send(c, "bluetooth", name, (on ? 1 : 0) | (car ? 2 : 0));
        }
    }

    /** Another family app (Plenty Clock) asks for music to play now: its intent's "play" (what to play, "stop" or
     *  "pause" to pause for a snooze) and "fade_seconds" go to Rust (event "wake"), and it finishes straight away,
     *  OK when something will play. The app subclasses this under its old activity name and declares it with the
     *  family's signature permission. No logic here. */
    public static class Wake extends android.app.Activity {
        @Override
        protected void onCreate(Bundle saved) {
            super.onCreate(saved);
            if (Build.VERSION.SDK_INT >= 27) { setShowWhenLocked(true); setTurnScreenOn(true); }
            Intent i = getIntent();
            String what = i == null ? null : i.getStringExtra("play");
            int fade = i == null ? 30 : i.getIntExtra("fade_seconds", 30);
            final String w = what == null ? "liked" : what;
            final android.content.Context app = getApplicationContext();
            new Thread(() -> {
                final String a = send(app, "wake", w, fade);
                runOnUiThread(() -> {
                    setResult(a != null ? RESULT_OK : RESULT_CANCELED);
                    finish();
                });
            }, "plenty-wake").start();
        }
    }

    /** Another family app (Plenty Clock) asks what an alarm should wake you up to: Rust gives the choices (event
     *  "wake_choices": a JSON array of [value, title, line]), shown in Android's own list dialog; the one picked goes
     *  back as "play" and "name". No logic here. */
    public static class WakePick extends android.app.Activity {
        @Override
        protected void onCreate(Bundle saved) {
            super.onCreate(saved);
            final android.content.Context app = getApplicationContext();
            new Thread(() -> {
                final String a = send(app, "wake_choices", "", 0);
                runOnUiThread(() -> show(a));
            }, "plenty-wake-pick").start();
        }

        private void show(String answer) {
            final List<String> values = new ArrayList<>();
            final List<String> titles = new ArrayList<>();
            List<CharSequence> rows = new ArrayList<>();
            String heading = "Wake up to";
            try {
                JSONArray arr = new JSONArray(answer == null ? "[]" : answer);
                for (int n = 0; n < arr.length(); n++) {
                    JSONArray r = arr.getJSONArray(n);
                    if (r.getString(0).isEmpty()) { heading = r.getString(1); continue; }
                    values.add(r.getString(0));
                    titles.add(r.getString(1));
                    String line = r.optString(2, "");
                    rows.add(line.isEmpty() ? r.getString(1) : r.getString(1) + "\n" + line);
                }
            } catch (Exception e) {
                // nothing to pick from
            }
            if (values.isEmpty()) {
                setResult(RESULT_CANCELED);
                finish();
                return;
            }
            android.app.AlertDialog d = new android.app.AlertDialog.Builder(this)
                .setTitle(heading)
                .setItems(rows.toArray(new CharSequence[0]), (dlg, which) -> {
                    setResult(RESULT_OK, new Intent().putExtra("play", values.get(which)).putExtra("name", titles.get(which)));
                    finish();
                })
                .setOnCancelListener(x -> {
                    setResult(RESULT_CANCELED);
                    finish();
                })
                .create();
            d.show();
        }
    }

    /** Another family app (Plenty Clock) says an alarm playing music was snoozed: event "wake_pause" to Rust. */
    public static class WakePause extends BroadcastReceiver {
        @Override
        public void onReceive(Context c, Intent i) {
            final PendingResult r = goAsync();
            final Context app = c.getApplicationContext();
            new Thread(() -> {
                send(app, "wake_pause", "", 0);
                r.finish();
            }, "plenty-wake-pause").start();
        }
    }
}
