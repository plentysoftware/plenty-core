package org.plentysoftware.shell;

import android.net.Uri;
import android.os.Build;
import android.os.SystemClock;
import android.telecom.Call;
import android.telecom.CallScreeningService;
import android.util.Log;

import org.json.JSONObject;

/**
 * The call-screening service of the default phone app: Android asks it about each incoming call before it rings.
 * The app's Rust answers event "screen" ({"number", "hidden"}) with {"block": true} (blocked numbers, hidden
 * numbers, numbers not in contacts, scam numbers when that's on: rejected, still in the call log unless the answer
 * also says "skip_log": true) or {"silence":
 * true} (Silence unknown callers: it doesn't ring, but still reaches voicemail and the call log). No answer lets it
 * ring. No logic here.
 */
public class PlentyScreening extends CallScreeningService {
    @Override
    public void onScreenCall(Call.Details details) {
        long start = SystemClock.elapsedRealtime();
        CallResponse.Builder r = new CallResponse.Builder();
        try {
            boolean incoming = Build.VERSION.SDK_INT < 29 || details.getCallDirection() == Call.Details.DIRECTION_INCOMING;
            if (incoming) {
                Uri h = details.getHandle();
                String number = h == null ? "" : h.getSchemeSpecificPart();
                JSONObject a = PlentyTelecom.answer(this, "screen", new JSONObject()
                    .put("number", number == null ? "" : number)
                    .put("hidden", number == null || number.isEmpty()).toString());
                if (a.optBoolean("block")) {
                    r.setDisallowCall(true).setRejectCall(true).setSkipNotification(true);
                    // left out of the call log too when the app says so (Plenty Core 0.34.5; Fossify does)
                    if (a.optBoolean("skip_log")) r.setSkipCallLog(true);
                } else if (a.optBoolean("silence") && Build.VERSION.SDK_INT >= 29) {
                    r.setSilenceCall(true);
                }
            }
        } catch (Exception e) {
            Log.w("PlentyScreening", "a call couldn't be screened: " + e.getClass().getSimpleName());
        }
        respondToCall(details, r.build());
        // how long the answer took (Android gives screening about 5 s, then the call rings unscreened); never the number
        Log.i("PlentyScreening", "screened in " + (SystemClock.elapsedRealtime() - start) + " ms");
    }
}
