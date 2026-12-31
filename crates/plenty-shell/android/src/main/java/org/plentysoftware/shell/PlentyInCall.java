package org.plentysoftware.shell;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.ActivityManager;
import android.app.Application;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.bluetooth.BluetoothDevice;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
import android.telecom.Call;
import android.telecom.CallAudioState;
import android.telecom.InCallService;
import android.telecom.VideoProfile;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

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
    // the calls whose ringing was silenced (Plenty Core 0.34.1; Talk's DB-05: a waiting call's Silence), so the app
    // can say "Ringing silenced" and keep the screen up; by id, gone with the call
    private static final Set<String> SILENCED = new HashSet<>();
    private PowerManager.WakeLock ear;

    // The app's own call screen is showing (plenty_shell::telecom::call_screen_shown). While it is, and the app is in
    // front, the call notification goes on a quiet channel: it stays (ongoing, call category, full-screen intent),
    // but doesn't drop down as a heads-up over the screen's own Decline and Answer, as the phone's own dialer does.
    // Leaving the screen, or the app going behind another, puts it back on its own channel, heads-up and all.
    private static volatile boolean screenShown;
    /** Whether the notification now up is the quiet one. */
    private boolean postedQuiet;
    private static boolean watchingScreens;
    private static final Handler main = new Handler(Looper.getMainLooper());
    private static final Application.ActivityLifecycleCallbacks screens = new Application.ActivityLifecycleCallbacks() {
        @Override public void onActivityCreated(Activity a, Bundle b) {}
        @Override public void onActivityStarted(Activity a) {}
        // a moment after, so Android's own idea of what's in front has caught up
        @Override public void onActivityResumed(Activity a) { main.postDelayed(PlentyInCall::refresh, 300); }
        @Override public void onActivityPaused(Activity a) { main.postDelayed(PlentyInCall::refresh, 300); }
        @Override public void onActivityStopped(Activity a) { main.postDelayed(PlentyInCall::refresh, 300); }
        @Override public void onActivitySaveInstanceState(Activity a, Bundle b) {}
        @Override public void onActivityDestroyed(Activity a) {}
    };

    /** The app says its call screen is showing, or isn't any more. */
    public static void screenShown(boolean on) {
        screenShown = on;
        main.post(PlentyInCall::refresh);
    }

    /** The app's own screen is in front of everything (not behind another app, the phone not locked). */
    private static boolean inFront() {
        ActivityManager.RunningAppProcessInfo me = new ActivityManager.RunningAppProcessInfo();
        ActivityManager.getMyMemoryState(me);
        return me.importance == ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND;
    }

    private static boolean quiet() {
        return screenShown && inFront();
    }

    /** On Android's main thread: the notification moved to the other channel when that changed. */
    private static void refresh() {
        PlentyInCall s = live;
        if (s == null || s.postedQuiet == quiet()) return;
        s.changed();
    }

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
        if (!watchingScreens) {
            watchingScreens = true;
            getApplication().registerActivityLifecycleCallbacks(screens);
        }
        idOf(call);
        call.registerCallback(callback);
        outgoing(call);
        changed();
    }

    /** A call going out to an emergency number starts the 24-hour pause on blocking (PlentyEmergency, TALK-08). */
    private void outgoing(Call call) {
        try {
            Call.Details d = call.getDetails();
            boolean out = Build.VERSION.SDK_INT >= 29
                ? d != null && d.getCallDirection() == Call.Details.DIRECTION_OUTGOING
                : call.getState() != Call.STATE_RINGING;
            Uri h = d == null ? null : d.getHandle();
            if (out && h != null) PlentyEmergency.calling(this, h.getSchemeSpecificPart());
        } catch (Exception e) {
            Log.w("PlentyInCall", "a new call couldn't be checked: " + e.getClass().getSimpleName());
        }
    }

    @Override
    public void onCallRemoved(Call call) {
        super.onCallRemoved(call);
        call.unregisterCallback(callback);
        changed();
        synchronized (PlentyInCall.class) {
            String id = IDS.remove(call);
            if (id != null) SILENCED.remove(id);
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
        PlentyRinging.update(this, null, false);
        super.onDestroy();
    }

    @SuppressWarnings("deprecation")
    private static String state(int s) {
        switch (s) {
            case Call.STATE_RINGING: return "ringing";
            case Call.STATE_DIALING: case Call.STATE_CONNECTING: return "dialling";
            // a call waiting for its SIM ("ask every time" on a phone with two): the app shows a SIM picker and
            // answers with act "sim" (Plenty Core 0.34.5; it waited at "Calling…" for ever before)
            case Call.STATE_SELECT_PHONE_ACCOUNT: return "choose_sim";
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
                        .put("sim", d == null || d.getAccountHandle() == null ? "" : d.getAccountHandle().getId())
                        .put("silenced", silenced(idOf(c)));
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
                    // the connected Bluetooth devices with their own names, and the one in use (Plenty Core 0.34.1;
                    // Talk's sound chooser, DB-01). Android 9 and later; a name Android won't give (no Nearby
                    // devices permission) is left empty, and the row still says Bluetooth
                    if (Build.VERSION.SDK_INT >= 28) {
                        JSONArray devices = new JSONArray();
                        Collection<BluetoothDevice> all = a.getSupportedBluetoothDevices();
                        if (all != null) {
                            for (BluetoothDevice b : all) {
                                devices.put(new JSONObject().put("address", b.getAddress()).put("name", nameOf(b)));
                            }
                        }
                        BluetoothDevice now = a.getActiveBluetoothDevice();
                        root.put("devices", devices).put("device", now == null ? "" : now.getAddress());
                    }
                }
            }
            root.put("calls", calls);
        } catch (Exception e) {
            Log.w(TAG, "the calls couldn't be read: " + e.getClass().getSimpleName());
        }
        return root.toString();
    }

    private static synchronized boolean silenced(String id) {
        return SILENCED.contains(id);
    }

    @SuppressLint("MissingPermission")
    private static String nameOf(BluetoothDevice b) {
        try {
            String n = b.getName();
            return n == null ? "" : n;
        } catch (SecurityException e) {
            return "";
        }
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
    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    private void changed() {
        JSONObject a = PlentyTelecom.answer(this, "calls", snapshot());
        // face down, pocket mode and reading over the ring run only while a call rings (Plenty Core 0.35.3)
        String rings = ringingId();
        PlentyRinging.update(this, rings, rings != null && silenced(rings));
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (getCalls().isEmpty() || a.optString("title").isEmpty()) {
            if (nm != null) nm.cancel(NOTE);
            postedQuiet = false;
            releaseEar();
            return;
        }
        if (a.optBoolean("ear")) holdEar(); else releaseEar();
        if (nm == null) return;
        String channel = a.optString("channel", "simple_dialer_call");
        boolean q = quiet();
        if (q) {
            // the quiet twin of the app's channel: low importance never drops down as a heads-up
            String name = a.optString("channelName", channel);
            channel = channel + "_on_screen";
            if (nm.getNotificationChannel(channel) == null) {
                NotificationChannel ch = new NotificationChannel(channel, name, NotificationManager.IMPORTANCE_LOW);
                ch.setSound(null, null);
                ch.enableVibration(false);
                nm.createNotificationChannel(ch);
            }
        } else if (nm.getNotificationChannel(channel) == null) {
            boolean loud = a.optBoolean("ringing");
            NotificationChannel ch = new NotificationChannel(channel, a.optString("channelName", channel),
                loud ? NotificationManager.IMPORTANCE_HIGH : NotificationManager.IMPORTANCE_DEFAULT);
            ch.setSound(null, null);
            nm.createNotificationChannel(ch);
        }
        // moving between the two channels: the one up goes first (a notification keeps the channel it was posted on)
        if (q != postedQuiet) nm.cancel(NOTE);
        Intent open = new Intent().setClassName(this, "org.plentysoftware.shell.PlentyActivity")
            .putExtra("plenty_open", "call").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        PendingIntent openPi = PendingIntent.getActivity(this, 1, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification.Builder b = new Notification.Builder(this, channel)
            .setSmallIcon(android.R.drawable.stat_sys_phone_call)
            .setContentTitle(a.optString("title"))
            .setContentText(a.optString("text"))
            .setOngoing(true)
            .setCategory(Notification.CATEGORY_CALL)
            // the running time's updates never alert again
            .setOnlyAlertOnce(true)
            .setContentIntent(openPi);
        boolean ringing = a.optBoolean("ringing");
        // the call screen over everything where Android allows it (Android 14 asks the person); else a plain notice
        if (ringing && this.checkSelfPermission(android.Manifest.permission.USE_FULL_SCREEN_INTENT) == android.content.pm.PackageManager.PERMISSION_GRANTED
            && (Build.VERSION.SDK_INT < 34 || (nm != null && nm.canUseFullScreenIntent()))) {
            b.setFullScreenIntent(openPi, true);
        }
        // the caller as a person (Plenty Core 0.34.5; AOSP's dialer does the same): under Do Not Disturb Android lets
        // a call notice through by who's calling, so a starred caller's call screen isn't held back. The contact's
        // lookup address from Rust, else the call's own tel: address
        String who = personUri(a);
        if (!who.isEmpty()) {
            if (Build.VERSION.SDK_INT >= 28) {
                b.addPerson(new android.app.Person.Builder().setName(a.optString("title")).setUri(who).build());
            } else {
                addPersonOld(b, who);
            }
        }
        JSONArray buttons = a.optJSONArray("buttons");
        if (buttons != null) {
            for (int i = 0; i < buttons.length() && i < 3; i++) {
                JSONObject btn = buttons.optJSONObject(i);
                if (btn == null) continue;
                PendingIntent pi;
                if ("answer".equals(btn.optString("action"))) {
                    // Answer opens the call screen and answers there (Plenty Core 0.34.5, as Fossify's): an activity,
                    // never a broadcast that then starts one (Android 12 and later stop those)
                    Intent ai = new Intent(open).putExtra(ANSWER, "answer");
                    pi = PendingIntent.getActivity(this, 20 + i, ai, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
                } else {
                    Intent bi = new Intent(this, Button.class).putExtra("action", btn.optString("action"));
                    pi = PendingIntent.getBroadcast(this, 10 + i, bi, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
                }
                b.addAction(new Notification.Action.Builder(null, btn.optString("label"), pi).build());
            }
        }
        boolean shown = false;
        try {
            nm.notify(NOTE, b.build());
            postedQuiet = q;
            shown = true;
        } catch (SecurityException e) {
            Log.w(TAG, "the call notification couldn't be shown");
        }
        // the call screen opened here too when the full-screen notice can't show it (Plenty Core 0.34.5, as
        // Fossify's): notifications off, or no full-screen permission (Android 14 and later). Once a ringing call
        boolean openNow = a.optBoolean("open");
        String ringId = ringingId();
        if (ringing && !q && ringId != null && !ringId.equals(openedFor) && (!shown || !fullScreenWorks(nm))) {
            openNow = true;
            openedFor = ringId;
        }
        if (openNow) {
            try {
                startActivity(open);
            } catch (Exception e) {
                Log.w(TAG, "the call screen couldn't be opened from the background");
                // the notice again, so the call can still be answered from it
                try {
                    nm.notify(NOTE, b.build());
                    postedQuiet = q;
                } catch (SecurityException again) {
                    Log.w(TAG, "the call notification couldn't be shown");
                }
            }
        }
    }

    /** The extra on the call screen's intent that answers the ringing call as it opens (PlentyActivity). */
    static final String ANSWER = "plenty_call_act";
    /** The ringing call the call screen was last opened for here (so it opens once). */
    private static String openedFor;

    /** Whether Android can show the full-screen call notice: notifications on, and on Android 14 and later the full-screen permission. */
    private static boolean fullScreenWorks(NotificationManager nm) {
        if (!nm.areNotificationsEnabled()) return false;
        return Build.VERSION.SDK_INT < 34 || nm.canUseFullScreenIntent();
    }

    /** The ringing call's id, or null. */
    private String ringingId() {
        for (Call x : getCalls()) if (x.getState() == Call.STATE_RINGING) return idOf(x);
        return null;
    }

    /** Who to put on the call notice: Rust's "person" (a contact's lookup address), else the main call's tel: address. */
    private String personUri(JSONObject a) {
        String p = a.optString("person");
        if (!p.isEmpty()) return p;
        Call main = null;
        for (Call x : getCalls()) if (x.getState() == Call.STATE_RINGING) main = x;
        if (main == null) for (Call x : getCalls()) if (x.getState() == Call.STATE_ACTIVE) main = x;
        if (main == null && !getCalls().isEmpty()) main = getCalls().get(0);
        Call.Details d = main == null ? null : main.getDetails();
        Uri h = d == null ? null : d.getHandle();
        if (h == null || h.getSchemeSpecificPart() == null || h.getSchemeSpecificPart().isEmpty()) return "";
        return "tel".equals(h.getScheme()) ? h.toString() : "";
    }

    @SuppressWarnings("deprecation")
    private static void addPersonOld(Notification.Builder b, String uri) {
        b.addPerson(uri);
    }

    /** The call screen opened from the call notice's Answer: answers the ringing call (PlentyActivity). */
    static void answerFrom(Intent intent) {
        if (intent == null || !intent.hasExtra(ANSWER)) return;
        String what = intent.getStringExtra(ANSWER);
        intent.removeExtra(ANSWER);
        if ("answer".equals(what)) act("", "answer", null);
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

    /** Does something to a call: answer, decline, reply (a text, as `key`), end, hold, unhold, merge, swap, split, keydown (with a key), keyup, silence (the ringing), sim (the SIM chosen, its phone account id as `key`). */
    // READ_PHONE_STATE and the ringer's right are checked in their cases; Lint still wants the library's own manifest to declare them
    @SuppressLint("MissingPermission")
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
            case "sim": {
                // the SIM for a call in "choose_sim": `key` is its phone account id (plenty_shell::telecom::sims)
                if (key == null || key.isEmpty() || s.checkSelfPermission(android.Manifest.permission.READ_PHONE_STATE) != android.content.pm.PackageManager.PERMISSION_GRANTED) return false;
                android.telecom.TelecomManager tm = s.getSystemService(android.telecom.TelecomManager.class);
                if (tm == null) return false;
                try {
                    for (android.telecom.PhoneAccountHandle h : tm.getCallCapablePhoneAccounts()) {
                        if (key.equals(h.getId())) {
                            c.phoneAccountSelected(h, false);
                            return true;
                        }
                    }
                } catch (SecurityException e) {
                    Log.w(TAG, "the SIMs couldn't be read");
                }
                return false;
            }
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
                // the ring stops and the call keeps ringing quietly (the default phone app may silence it); a waiting
                // call's tone too. The call is marked, so the screen stays up and says so (Plenty Core 0.34.1)
                try {
                    android.telecom.TelecomManager tm = s.getSystemService(android.telecom.TelecomManager.class);
                    // only the default phone app (or one Android lets change the phone's state) may quiet the ringer
                    boolean dialer = s.checkSelfPermission(android.Manifest.permission.MODIFY_PHONE_STATE) == android.content.pm.PackageManager.PERMISSION_GRANTED;
                    if (!dialer && Build.VERSION.SDK_INT >= 29) {
                        android.app.role.RoleManager rm = s.getSystemService(android.app.role.RoleManager.class);
                        dialer = rm != null && rm.isRoleHeld(android.app.role.RoleManager.ROLE_DIALER);
                    } else if (!dialer && tm != null) {
                        dialer = s.getPackageName().equals(tm.getDefaultDialerPackage());
                    }
                    if (!dialer) return false;
                    if (tm != null) tm.silenceRinger();
                    synchronized (PlentyInCall.class) {
                        SILENCED.add(idOf(c));
                    }
                    main.post(s::changed);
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

    /** Sends the sound to "earpiece", "speaker", "bluetooth", "bluetooth:<address>" (one device) or "headset". */
    @SuppressLint("MissingPermission")
    public static void route(String to) {
        PlentyInCall s = live;
        if (s == null) return;
        if (to != null && to.startsWith("bluetooth:") && Build.VERSION.SDK_INT >= 28
            && (Build.VERSION.SDK_INT < 31 || s.checkSelfPermission(android.Manifest.permission.BLUETOOTH_CONNECT) == android.content.pm.PackageManager.PERMISSION_GRANTED)) {
            String address = to.substring("bluetooth:".length());
            CallAudioState a = s.getCallAudioState();
            if (a != null && a.getSupportedBluetoothDevices() != null) {
                for (BluetoothDevice b : a.getSupportedBluetoothDevices()) {
                    if (b.getAddress().equals(address)) {
                        s.requestBluetoothAudio(b);
                        return;
                    }
                }
            }
            to = "bluetooth";
        }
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
