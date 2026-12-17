package org.plentysoftware.shell;

import android.app.Activity;
import android.app.role.RoleManager;
import android.content.Intent;
import android.os.Build;
import android.os.Bundle;
import android.provider.Telephony;
import android.telecom.TelecomManager;
import android.util.Log;

/**
 * Asks Android to make this app the phone's default phone ("dialer") or texting ("sms") app, the only way it can be
 * asked: an activity's request, whose answer comes back to an activity. The answer goes to the app's Rust as event
 * "role" with {"role", "held"}. On Android 8 and 9 the older requests. No logic here.
 */
public final class PlentyRoles extends Activity {
    private String role;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        role = getIntent().getStringExtra("role");
        if (saved != null) return;
        Intent i = null;
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                RoleManager rm = getSystemService(RoleManager.class);
                String r = "sms".equals(role) ? RoleManager.ROLE_SMS : RoleManager.ROLE_DIALER;
                if (rm != null && rm.isRoleAvailable(r)) i = rm.createRequestRoleIntent(r);
            } else if ("sms".equals(role)) {
                i = new Intent(Telephony.Sms.Intents.ACTION_CHANGE_DEFAULT)
                    .putExtra(Telephony.Sms.Intents.EXTRA_PACKAGE_NAME, getPackageName());
            } else {
                i = new Intent(TelecomManager.ACTION_CHANGE_DEFAULT_DIALER)
                    .putExtra(TelecomManager.EXTRA_CHANGE_DEFAULT_DIALER_PACKAGE_NAME, getPackageName());
            }
            if (i != null) {
                startActivityForResult(i, 1);
                return;
            }
        } catch (Exception e) {
            Log.w("PlentyRoles", "the role couldn't be asked for: " + e.getClass().getSimpleName());
        }
        done();
    }

    @Override
    protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        done();
    }

    private void done() {
        boolean held = "sms".equals(role) ? PlentyTelecom.isSms(this) : PlentyTelecom.isDialer(this);
        PlentyTelecom.tell(this, "role", "{\"role\":\"" + ("sms".equals(role) ? "sms" : "dialer") + "\",\"held\":" + held + "}");
        finish();
    }
}
