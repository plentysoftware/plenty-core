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
 * numbers, numbers not in contacts, scam numbers when that's on: rejected, and always still in the call log, so a
 * call back is never lost) or {"silence": true} (Silence unknown callers: it doesn't ring, but still reaches
 * voicemail and the call log). No answer lets it ring.
 *
 * One rule is kept here whatever the app answers (Plenty Core 0.35.0, TALK-08): a call from an emergency number,
 * or any call in the 24 hours after a call to one (PlentyEmergency), is never blocked, rejected or silenced, and the
 * app isn't asked. The call log is never skipped (the old "skip_log" answer is ignored).
 */
public class PlentyScreening extends CallScreeningService {
    @Override
    public void onScreenCall(Call.Details details) {
        long start = SystemClock.elapsedRealtime();
        CallResponse.Builder r = new CallResponse.Builder();
        try {
            boolean incoming = true;
            if (Build.VERSION.SDK_INT >= 29) incoming = details.getCallDirection() == Call.Details.DIRECTION_INCOMING;
            if (incoming) {
                Uri h = details.getHandle();
                String number = h == null ? "" : h.getSchemeSpecificPart();
                if (PlentyEmergency.isEmergency(this, number) || PlentyEmergency.paused(this)) {
                    // let it ring: never blocked or silenced (TALK-08)
                    respondToCall(details, r.build());
                    Log.i("PlentyScreening", "let ring (emergency rule) in " + (SystemClock.elapsedRealtime() - start) + " ms");
                    return;
                }
                JSONObject a = PlentyTelecom.answer(this, "screen", new JSONObject()
                    .put("number", number == null ? "" : number)
                    .put("hidden", number == null || number.isEmpty()).toString());
                if (a.optBoolean("block")) {
                    // rejected, never left out of the call log (Plenty Core 0.35.0, TALK-08)
                    r.setDisallowCall(true).setRejectCall(true).setSkipNotification(true).setSkipCallLog(false);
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
