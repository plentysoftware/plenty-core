package org.plentysoftware.shell;

import android.app.KeyguardManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.PowerManager;

import java.util.ArrayList;
import java.util.concurrent.ConcurrentLinkedQueue;

/**
 * The screen signals (docs/SHELL.md "Presence"; plenty_shell::presence): "screen unlocked" (USER_PRESENT), "screen
 * on" and "screen off", heard only while Rust asks (Plenty Find asks only while driving). Android delivers these only
 * to receivers registered while the app runs, so this registers one on the app's context and keeps what it hears as
 * lines Rust takes. No permission is needed. No logic here.
 */
public final class PlentyPresence {
    private static final ConcurrentLinkedQueue<String> HEARD = new ConcurrentLinkedQueue<>();
    private static BroadcastReceiver receiver;

    private PlentyPresence() {
    }

    public static synchronized void start(Context c) {
        if (receiver != null) return;
        Context app = c.getApplicationContext();
        PowerManager pm = app.getSystemService(PowerManager.class);
        KeyguardManager km = app.getSystemService(KeyguardManager.class);
        long now = System.currentTimeMillis();
        boolean on = pm != null && pm.isInteractive();
        boolean locked = km != null && km.isKeyguardLocked();
        HEARD.add((on ? (locked ? "on " : "unlocked ") : "off ") + now);
        receiver = new BroadcastReceiver() {
            @Override
            public void onReceive(Context ctx, Intent intent) {
                String a = intent.getAction();
                long t = System.currentTimeMillis();
                if (Intent.ACTION_USER_PRESENT.equals(a)) HEARD.add("unlocked " + t);
                else if (Intent.ACTION_SCREEN_ON.equals(a)) HEARD.add("on " + t);
                else if (Intent.ACTION_SCREEN_OFF.equals(a)) HEARD.add("off " + t);
                if (HEARD.size() > 5000) HEARD.poll();
            }
        };
        IntentFilter f = new IntentFilter();
        f.addAction(Intent.ACTION_USER_PRESENT);
        f.addAction(Intent.ACTION_SCREEN_ON);
        f.addAction(Intent.ACTION_SCREEN_OFF);
        // system broadcasts: not exported matters only for others' broadcasts, which these aren't
        if (android.os.Build.VERSION.SDK_INT >= 33) app.registerReceiver(receiver, f, Context.RECEIVER_NOT_EXPORTED);
        else app.registerReceiver(receiver, f);
    }

    public static synchronized void stop(Context c) {
        if (receiver == null) return;
        try {
            c.getApplicationContext().unregisterReceiver(receiver);
        } catch (Throwable ignored) {
            // already gone
        }
        receiver = null;
        HEARD.add("off " + System.currentTimeMillis());
    }

    public static String[] take(Context c) {
        ArrayList<String> out = new ArrayList<>();
        String s;
        while ((s = HEARD.poll()) != null) out.add(s);
        return out.toArray(new String[0]);
    }
}
