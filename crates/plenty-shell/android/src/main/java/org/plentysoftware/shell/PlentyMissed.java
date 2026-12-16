package org.plentysoftware.shell;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.util.Log;

import org.json.JSONObject;

/**
 * Missed calls, for the default phone app: once an app is the default, Android stops showing its own missed-call
 * notification and sends TelecomManager.ACTION_SHOW_MISSED_CALLS_NOTIFICATION instead (how many, and the number when
 * there's one). Handed to Rust as "missed_calls" ({"count", "number"}); Rust shows (or takes away) the notification.
 * No logic here.
 */
public class PlentyMissed extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent intent) {
        if (intent == null || !"android.telecom.action.SHOW_MISSED_CALLS_NOTIFICATION".equals(intent.getAction())) return;
        try {
            String number = intent.getStringExtra("android.telecom.extra.NOTIFICATION_PHONE_NUMBER");
            PlentyTelecom.tell(c, "missed_calls", new JSONObject()
                .put("count", intent.getIntExtra("android.telecom.extra.NOTIFICATION_COUNT", 0))
                .put("number", number == null ? "" : number).toString());
        } catch (Exception e) {
            Log.w("PlentyMissed", "a missed call couldn't be handed over: " + e.getClass().getSimpleName());
        }
    }
}
