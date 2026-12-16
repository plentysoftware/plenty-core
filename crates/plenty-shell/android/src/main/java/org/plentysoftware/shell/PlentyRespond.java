package org.plentysoftware.shell;

import android.app.Service;
import android.content.Intent;
import android.net.Uri;
import android.os.IBinder;
import android.util.Log;

import org.json.JSONObject;

/**
 * Android's "respond via message" for the default texting app: a quick reply chosen on a ringing call (the phone app's
 * Reply with a text) is sent by the texting app, headless. Hands the number and words to the app's Rust as event
 * "respond". No logic here.
 */
public class PlentyRespond extends Service {
    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        try {
            if (intent != null) {
                Uri u = intent.getData();
                String number = u == null ? "" : u.getSchemeSpecificPart();
                CharSequence text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
                PlentyTelecom.tell(this, "respond", new JSONObject()
                    .put("number", number == null ? "" : number)
                    .put("text", text == null ? "" : text.toString()).toString());
            }
        } catch (Exception e) {
            Log.w("PlentyRespond", "a quick reply couldn't be handed on: " + e.getClass().getSimpleName());
        }
        stopSelf(startId);
        return START_NOT_STICKY;
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
