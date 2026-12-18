package org.plentysoftware.shell;

import android.annotation.SuppressLint;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.PowerManager;
import android.telecom.Call;
import android.telecom.CallAudioState;
import android.telecom.InCallService;
import android.telecom.VideoProfile;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * The in-call service of the default phone app (Plenty Talk, Plenty Phone): Android hands every call here. Each
 * change (a call ringing, answered, held, ended; the speaker, mute) goes to the app's Rust as event "calls" with every
 * call and the sound's route, and Rust answers with the notification's words and what to do (open the call screen
 * now, keep the screen off at the ear). The call screen itself is the app's own screen in PlentyActivity (opened
 * with plenty_open "call"); the app stays usable during a call. Buttons on the notification come back through
 * {@link Button}. No logic and no words here.
 */
public class PlentyInCall extends InCallService {
    static final String TAG = "PlentyInCall";
    static final int NOTE = 0x7a1c;
    private static PlentyInCall live;
    private static final Map<Call, String> IDS = new LinkedHashMap<>();
    private static int next = 1;
    private PowerManager.WakeLock ear;

    private final Call.Callback callback = new Call.Callback() {
        @Override public void onStateChanged(Call call, int state) { changed(); }
        @Override public void onDetailsChanged(Call call, Call.Details details) { changed(); }
        @Override public void onConferenceableCallsChanged(Call call, List<Call> calls) { changed(); }
        @Override public void onChildrenChanged(Call call, List<Call> children) { changed(); }
    };

    static synchronized String idOf(Call c) {
        String id = IDS.get(c);
        if (id == null) {
            id = "c" + (next++);
            IDS.put(c, id);
        }
        return id;
    }

    static synchronized Call byId(String id) {
        for (Map.Entry<Call, String> e : IDS.entrySet()) if (e.getValue().equals(id)) return e.getKey();
        return null;
    }

    @Override
    public void onCallAdded(Call call) {
        super.onCallAdded(call);
        live = this;
        idOf(call);
        call.registerCallback(callback);
        changed();
    }

    @Override
    public void onCallRemoved(Call call) {
        super.onCallRemoved(call);
        call.unregisterCallback(callback);
        changed();
        synchronized (PlentyInCall.class) {
            IDS.remove(call);
        }
    }

    @Override
    public void onCallAudioStateChanged(CallAudioState audioState) {
        super.onCallAudioStateChanged(audioState);
        changed();
    }

    @Override
    public void onDestroy() {
        if (live == this) live = null;
        releaseEar();
        super.onDestroy();
    }

    @SuppressWarnings("deprecation")
    private static String state(int s) {
        switch (s) {
            case Call.STATE_RINGING: return "ringing";
            case Call.STATE_DIALING: case Call.STATE_CONNECTING: case Call.STATE_SELECT_PHONE_ACCOUNT: return "dialling";
            case Call.STATE_ACTIVE: return "active";
            case Call.STATE_HOLDING: return "holding";
            case Call.STATE_DISCONNECTING: case Call.STATE_DISCONNECTED: return "ended";
            default: return "dialling";
        }
    }

    /** Every call and the sound's route, as JSON for Rust. */
    @SuppressWarnings("deprecation")
    static String snapshot() {
        JSONObject root = new JSONObject();
        try {
            JSONArray calls = new JSONArray();
            PlentyInCall s = live;
            if (s != null) {
                for (Call c : s.getCalls()) {
                    Call.Details d = c.getDetails();
                    Uri h = d == null ? null : d.getHandle();
                    JSONObject o = new JSONObject()
                        .put("id", idOf(c))
                        .put("number", h == null ? "" : h.getSchemeSpecificPart())
                        .put("state", state(c.getState()))
                        .put("connected", d == null ? 0 : d.getConnectTimeMillis())
                        .put("incoming", d != null && Build.VERSION.SDK_INT >= 29 && d.getCallDirection() == Call.Details.DIRECTION_INCOMING)
                        .put("conference", d != null && d.hasProperty(Call.Details.PROPERTY_CONFERENCE))
                        .put("parent", c.getParent() == null ? "" : idOf(c.getParent()))
                        .put("canMerge", !c.getConferenceableCalls().isEmpty()
                            || (d != null && d.can(Call.Details.CAPABILITY_MERGE_CONFERENCE)))
                        .put("canSwap", d != null && d.can(Call.Details.CAPABILITY_SWAP_CONFERENCE))
                        .put("canHold", d != null && d.can(Call.Details.CAPABILITY_HOLD))
                        .put("sim", d == null || d.getAccountHandle() == null ? "" : d.getAccountHandle().getId());
                    calls.put(o);
                }
                CallAudioState a = s.getCallAudioState();
                if (a != null) {
                    JSONArray routes = new JSONArray();
                    int m = a.getSupportedRouteMask();
                    if ((m & CallAudioState.ROUTE_EARPIECE) != 0) routes.put("earpiece");
                    if ((m & CallAudioState.ROUTE_SPEAKER) != 0) routes.put("speaker");
                    if ((m & CallAudioState.ROUTE_BLUETOOTH) != 0) routes.put("bluetooth");
                    if ((m & CallAudioState.ROUTE_WIRED_HEADSET) != 0) routes.put("headset");
                    root.put("muted", a.isMuted()).put("route", route(a.getRoute())).put("routes", routes);
                }
            }
            root.put("calls", calls);
        } catch (Exception e) {
            Log.w(TAG, "the calls couldn't be read: " + e.getClass().getSimpleName());
        }
        return root.toString();
    }

    private static String route(int r) {
        switch (r) {
            case CallAudioState.ROUTE_SPEAKER: return "speaker";
            case CallAudioState.ROUTE_BLUETOOTH: return "bluetooth";
            case CallAudioState.ROUTE_WIRED_HEADSET: return "headset";
            default: return "earpiece";
        }
    }

    /** Something changed: tells Rust, then shows what it says. */
    private void changed() {
        JSONObject a = PlentyTelecom.answer(this, "calls", snapshot());
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (getCalls().isEmpty() || a.optString("title").isEmpty()) {
            if (nm != null) nm.cancel(NOTE);
            releaseEar();
            return;
        }
        if (a.optBoolean("ear")) holdEar(); else releaseEar();
        if (nm == null) return;
        String channel = a.optString("channel", "simple_dialer_call");
        if (nm.getNotificationChannel(channel) == null) {
            boolean loud = a.optBoolean("ringing");
            NotificationChannel ch = new NotificationChannel(channel, a.optString("channelName", channel),
                loud ? NotificationManager.IMPORTANCE_HIGH : NotificationManager.IMPORTANCE_DEFAULT);
            ch.setSound(null, null);
            nm.createNotificationChannel(ch);
        }
        Intent open = new Intent().setClassName(this, "org.plentysoftware.shell.PlentyActivity")
            .putExtra("plenty_open", "call").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        PendingIntent openPi = PendingIntent.getActivity(this, 1, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification.Builder b = new Notification.Builder(this, channel)
            .setSmallIcon(android.R.drawable.stat_sys_phone_call)
            .setContentTitle(a.optString("title"))
            .setContentText(a.optString("text"))
            .setOngoing(true)
            .setCategory(Notification.CATEGORY_CALL)
            .setContentIntent(openPi);
        if (a.optBoolean("ringing")) b.setFullScreenIntent(openPi, true);
        JSONArray buttons = a.optJSONArray("buttons");
        if (buttons != null) {
            for (int i = 0; i < buttons.length() && i < 3; i++) {
                JSONObject btn = buttons.optJSONObject(i);
                if (btn == null) continue;
                Intent bi = new Intent(this, Button.class).putExtra("action", btn.optString("action"));
                PendingIntent pi = PendingIntent.getBroadcast(this, 10 + i, bi, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
                b.addAction(new Notification.Action.Builder(null, btn.optString("label"), pi).build());
            }
        }
        try {
            nm.notify(NOTE, b.build());
        } catch (SecurityException e) {
            Log.w(TAG, "the call notification couldn't be shown");
        }
        if (a.optBoolean("open")) {
            try {
                startActivity(open);
            } catch (Exception e) {
                Log.w(TAG, "the call screen couldn't be opened from the background");
            }
        }
    }

    @SuppressLint("WakelockTimeout")
    private void holdEar() {
        if (ear != null && ear.isHeld()) return;
        PowerManager pm = getSystemService(PowerManager.class);
        if (pm == null || !pm.isWakeLockLevelSupported(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK)) return;
        ear = pm.newWakeLock(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK, "plenty:ear");
        ear.acquire();
    }

    private void releaseEar() {
        if (ear != null && ear.isHeld()) ear.release();
        ear = null;
    }

    // ---------------------------------------------------------------- what Rust (and the notification) asks for

    /** Does something to a call: answer, decline, reply (a text, as `key`), end, hold, unhold, merge, swap, split, keydown (with a key), keyup, silence (the ringing). */
    public static boolean act(String id, String what, String key) {
        Call c = byId(id);
        PlentyInCall s = live;
        if (s == null) return false;
        if (c == null) {
            // the main call: the ringing one, else the active one, else the first
            for (Call x : s.getCalls()) if ("ringing".equals(state(x.getState()))) c = x;
            if (c == null) for (Call x : s.getCalls()) if ("active".equals(state(x.getState()))) c = x;
            if (c == null && !s.getCalls().isEmpty()) c = s.getCalls().get(0);
            if (c == null) return false;
        }
        switch (what) {
            case "answer": c.answer(VideoProfile.STATE_AUDIO_ONLY); return true;
            case "decline": c.reject(false, null); return true;
            case "reply": c.reject(true, key); return true;
            case "end": c.disconnect(); return true;
            case "hold": c.hold(); return true;
            case "unhold": c.unhold(); return true;
            case "merge": {
                List<Call> with = c.getConferenceableCalls();
                if (!with.isEmpty()) c.conference(with.get(0)); else c.mergeConference();
                return true;
            }
            case "swap": c.swapConference(); return true;
            case "split": c.splitFromConference(); return true;
            case "keydown": if (key != null && !key.isEmpty()) c.playDtmfTone(key.charAt(0)); return true;
            case "keyup": c.stopDtmfTone(); return true;
            case "silence": {
                // the ring stops and the call keeps ringing quietly (the default phone app may silence it)
                try {
                    android.telecom.TelecomManager tm = s.getSystemService(android.telecom.TelecomManager.class);
                    if (tm != null) tm.silenceRinger();
                    return true;
                } catch (SecurityException e) {
                    return false;
                }
            }
            default: return false;
        }
    }

    /** Mutes or unmutes. */
    public static void mute(boolean on) {
        PlentyInCall s = live;
        if (s != null) s.setMuted(on);
    }

    /** Sends the sound to "earpiece", "speaker", "bluetooth" or "headset". */
    public static void route(String to) {
        PlentyInCall s = live;
        if (s == null) return;
        int r = "speaker".equals(to) ? CallAudioState.ROUTE_SPEAKER
            : "bluetooth".equals(to) ? CallAudioState.ROUTE_BLUETOOTH
            : "headset".equals(to) ? CallAudioState.ROUTE_WIRED_HEADSET : CallAudioState.ROUTE_EARPIECE;
        s.setAudioRoute(r);
    }

    /** The calls now (the same JSON as the "calls" event). */
    public static String calls() {
        return snapshot();
    }

    /** A button on the call notification: hands its action to Rust's "calls" answer, or acts on the main call. */
    public static class Button extends BroadcastReceiver {
        @Override
        public void onReceive(Context context, Intent intent) {
            String action = intent.getStringExtra("action");
            if (action == null) return;
            String answer = PlentyTelecom.tell(context, "call_button", "{\"action\":\"" + action.replace("\"", "") + "\"}");
            if (answer.isEmpty()) {
                // Rust couldn't be reached: the plain meaning of the button
                if (action.equals("mute")) mute(true);
                else if (action.equals("speaker")) route("speaker");
                else act("", action, null);
            }
        }
    }

    /** The calls' ids in order (for tests on the phone). */
    static List<String> ids() {
        synchronized (PlentyInCall.class) {
            return new ArrayList<>(IDS.values());
        }
    }
}
