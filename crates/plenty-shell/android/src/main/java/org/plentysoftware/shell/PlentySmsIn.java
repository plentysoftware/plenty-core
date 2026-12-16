package org.plentysoftware.shell;

import android.app.Activity;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.provider.Telephony;
import android.telephony.SmsMessage;
import android.util.Base64;
import android.util.Log;

import org.json.JSONObject;

import java.io.File;
import java.nio.file.Files;

/**
 * Texts arriving and the answers to texts sent, for the default texting app (docs/SHELL.md "Calls and texts"):
 * SMS_DELIVER ("sms": the number, the words, when, the SIM), WAP_PUSH_DELIVER ("wap": a picture message's notice,
 * as base64), and the sent, delivered, MMS sent and MMS downloaded answers. Each goes to the app's Rust, which keeps
 * the text in Android's store and shows it. No logic here.
 */
public class PlentySmsIn extends BroadcastReceiver {
    static final String SENT = "org.plentysoftware.shell.SMS_SENT";
    static final String DELIVERED = "org.plentysoftware.shell.SMS_DELIVERED";
    static final String MMS_SENT = "org.plentysoftware.shell.MMS_SENT";
    static final String MMS_DOWNLOADED = "org.plentysoftware.shell.MMS_DOWNLOADED";

    @Override
    public void onReceive(Context context, Intent intent) {
        String action = intent.getAction();
        if (action == null) return;
        PendingResult pending = goAsync();
        try {
            handle(context, intent, action);
        } catch (Exception e) {
            Log.w("PlentySmsIn", "a text couldn't be handed on: " + e.getClass().getSimpleName());
        } finally {
            pending.finish();
        }
    }

    private void handle(Context c, Intent intent, String action) throws Exception {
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
                PlentyTelecom.tell(c, kind, new JSONObject()
                    .put("id", intent.getStringExtra("id"))
                    .put("last", intent.getIntExtra("part", 1) == 1)
                    .put("ok", getResultCode() == Activity.RESULT_OK)
                    .put("code", getResultCode()).toString());
                break;
            }
            case MMS_DOWNLOADED: {
                String id = intent.getStringExtra("id");
                File f = new File(new File(c.getCacheDir(), "plenty"), "mms-in-" + (id == null ? "" : id.replaceAll("[^A-Za-z0-9]", "")) + ".pdu");
                String pdu = "";
                if (getResultCode() == Activity.RESULT_OK && f.exists() && f.length() < 8 * 1024 * 1024) {
                    pdu = Base64.encodeToString(Files.readAllBytes(f.toPath()), Base64.NO_WRAP);
                }
                if (f.exists() && !f.delete()) Log.w("PlentySmsIn", "a downloaded picture message stayed in the cache");
                PlentyTelecom.tell(c, "mms_downloaded", new JSONObject()
                    .put("id", id).put("ok", !pdu.isEmpty()).put("pdu", pdu).put("sub", sub).toString());
                break;
            }
            default:
        }
    }
}
