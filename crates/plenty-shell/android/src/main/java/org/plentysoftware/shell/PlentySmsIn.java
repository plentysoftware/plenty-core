package org.plentysoftware.shell;

import android.app.Activity;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.SystemClock;
import android.provider.Telephony;
import android.telephony.SmsMessage;
import android.util.Base64;
import android.util.Log;

import org.json.JSONObject;

import java.io.File;
import java.nio.file.Files;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Texts arriving and the answers to texts sent, for the default texting app (docs/SHELL.md "Calls and texts"):
 * SMS_DELIVER ("sms": the number, the words, when, the SIM), WAP_PUSH_DELIVER ("wap": a picture message's notice,
 * as base64), and the sent, delivered (with the report's own status), MMS sent and MMS downloaded answers (each
 * with Android's raw result code, and a picture message's with the carrier's HTTP status). Each goes
 * to the app's Rust, which keeps the text in Android's store and shows it, on one worker thread (never Android's main
 * thread), the broadcast finished in a finally. No logic here.
 */
public class PlentySmsIn extends BroadcastReceiver {
    static final String SENT = "org.plentysoftware.shell.SMS_SENT";
    static final String DELIVERED = "org.plentysoftware.shell.SMS_DELIVERED";
    static final String MMS_SENT = "org.plentysoftware.shell.MMS_SENT";
    static final String MMS_DOWNLOADED = "org.plentysoftware.shell.MMS_DOWNLOADED";
    static final String TAG = "PlentySmsIn";
    /** SmsManager.EXTRA_MMS_HTTP_STATUS: the carrier's HTTP status for a picture message sent or fetched. */
    static final String HTTP_STATUS = "android.telephony.extra.MMS_HTTP_STATUS";

    /**
     * The one worker every text and report is handled on, in the order they came (Plenty Core 0.34.5, as Fossify's
     * SmsReceiver): loading the app's Rust on a cold start, keeping the text, the name lookup and the notice no longer
     * hold Android's main thread, and the broadcast is finished whatever happens.
     */
    private static final ExecutorService WORKER = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "plenty-texts-in");
        t.setDaemon(true);
        return t;
    });

    @Override
    public void onReceive(Context context, Intent intent) {
        String action = intent.getAction();
        if (action == null) return;
        PendingResult pending = goAsync();
        // the result code is the broadcast's own: read it here, before the work moves to the worker
        int code = getResultCode();
        Context app = context.getApplicationContext() != null ? context.getApplicationContext() : context;
        try {
            WORKER.execute(() -> {
                long start = SystemClock.elapsedRealtime();
                try {
                    handle(app, intent, action, code);
                } catch (Throwable t) {
                    Log.w(TAG, "a text couldn't be handed on: " + t.getClass().getSimpleName());
                } finally {
                    pending.finish();
                }
                Log.i(TAG, kindOf(action) + " handled in " + (SystemClock.elapsedRealtime() - start) + " ms");
            });
        } catch (Throwable t) {
            // the worker refused it (it never should): done here instead, still finished
            Log.w(TAG, "the texts' worker refused one: " + t.getClass().getSimpleName());
            try {
                handle(app, intent, action, code);
            } catch (Throwable u) {
                Log.w(TAG, "a text couldn't be handed on: " + u.getClass().getSimpleName());
            } finally {
                pending.finish();
            }
        }
    }

    /** The kind of broadcast, for the log (never a number or words). */
    private static String kindOf(String action) {
        if (Telephony.Sms.Intents.SMS_DELIVER_ACTION.equals(action)) return "a text";
        if (Telephony.Sms.Intents.WAP_PUSH_DELIVER_ACTION.equals(action)) return "a picture message's notice";
        if (MMS_DOWNLOADED.equals(action)) return "a fetched picture message";
        return "a sending report";
    }

    private static void handle(Context c, Intent intent, String action, int result) throws Exception {
        int sub = intent.getIntExtra("subscription", intent.getIntExtra("android.telephony.extra.SUBSCRIPTION_INDEX", -1));
        switch (action) {
            case Telephony.Sms.Intents.SMS_DELIVER_ACTION: {
                SmsMessage[] parts = Telephony.Sms.Intents.getMessagesFromIntent(intent);
                if (parts == null || parts.length == 0) return;
                StringBuilder body = new StringBuilder();
                for (SmsMessage m : parts) if (m != null && m.getMessageBody() != null) body.append(m.getMessageBody());
                SmsMessage first = parts[0];
                JSONObject o = new JSONObject()
                    .put("address", first.getDisplayOriginatingAddress() == null ? "" : first.getDisplayOriginatingAddress())
                    .put("body", body.toString())
                    .put("date", System.currentTimeMillis())
                    .put("sent", first.getTimestampMillis())
                    .put("sub", sub)
                    .put("centre", first.getServiceCenterAddress() == null ? "" : first.getServiceCenterAddress());
                PlentyTelecom.tell(c, "sms", o.toString());
                break;
            }
            case Telephony.Sms.Intents.WAP_PUSH_DELIVER_ACTION: {
                byte[] pdu = intent.getByteArrayExtra("data");
                if (pdu == null) return;
                PlentyTelecom.tell(c, "wap", new JSONObject()
                    .put("pdu", Base64.encodeToString(pdu, Base64.NO_WRAP)).put("sub", sub).toString());
                break;
            }
            case SENT: case DELIVERED: case MMS_SENT: {
                String kind = SENT.equals(action) ? "sms_sent" : DELIVERED.equals(action) ? "sms_delivered" : "mms_sent";
                JSONObject o = new JSONObject()
                    .put("id", intent.getStringExtra("id"))
                    .put("last", intent.getIntExtra("part", 1) == 1)
                    // `ok` only for Activity.RESULT_OK (-1); `code` is Android's raw result code, so the app can tell 0
                    // (RESULT_ERROR_NONE, which a phone with no SIM gives for a text that never went) from a sent one
                    .put("ok", result == Activity.RESULT_OK)
                    .put("code", result);
                if (MMS_SENT.equals(action)) {
                    // the carrier's HTTP status for a picture message (Plenty Core 0.35.0), 0 when Android gave none
                    o.put("http", intent.getIntExtra(HTTP_STATUS, 0));
                }
                if (DELIVERED.equals(action)) {
                    // the report itself, which says whether the text really arrived (Plenty Core 0.34.5): its status,
                    // its format and its pdu (plenty_shell::telecom::Delivery)
                    byte[] pdu = intent.getByteArrayExtra("pdu");
                    String format = intent.getStringExtra("format");
                    int status = -1;
                    if (pdu != null) {
                        try {
                            SmsMessage m = SmsMessage.createFromPdu(pdu, format == null ? "3gpp" : format);
                            if (m != null) status = m.getStatus();
                        } catch (Exception e) {
                            Log.w(TAG, "a delivery report couldn't be read: " + e.getClass().getSimpleName());
                        }
                    }
                    o.put("status", status).put("format", format == null ? "" : format)
                        .put("pdu", pdu == null ? "" : Base64.encodeToString(pdu, Base64.NO_WRAP));
                }
                PlentyTelecom.tell(c, kind, o.toString());
                break;
            }
            case MMS_DOWNLOADED: {
                String id = intent.getStringExtra("id");
                File f = new File(new File(c.getCacheDir(), "plenty"), "mms-in-" + (id == null ? "" : id.replaceAll("[^A-Za-z0-9]", "")) + ".pdu");
                String pdu = "";
                if (result == Activity.RESULT_OK && f.exists() && f.length() < 8 * 1024 * 1024) {
                    pdu = Base64.encodeToString(Files.readAllBytes(f.toPath()), Base64.NO_WRAP);
                }
                if (f.exists() && !f.delete()) Log.w(TAG, "a downloaded picture message stayed in the cache");
                PlentyTelecom.tell(c, "mms_downloaded", new JSONObject()
                    .put("id", id).put("ok", !pdu.isEmpty()).put("pdu", pdu).put("sub", sub)
                    // Android's raw result code (an SmsManager.MMS_ERROR_* when it failed) and the carrier's HTTP
                    // status (Plenty Core 0.35.0), so the app can say why in plain words
                    .put("code", result).put("http", intent.getIntExtra(HTTP_STATUS, 0)).toString());
                break;
            }
            default:
        }
    }
}
