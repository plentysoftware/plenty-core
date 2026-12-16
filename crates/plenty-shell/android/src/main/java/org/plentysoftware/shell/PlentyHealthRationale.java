package org.plentysoftware.shell;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;

/**
 * The screen Health Connect opens when a person asks why an app wants their health data (Health Connect requires one,
 * docs/SHELL.md "Health Connect"): it opens the app at its Permissions page, where the privacy policy is one tap
 * away. It shows nothing itself and closes straight away. No logic here.
 */
public class PlentyHealthRationale extends Activity {
    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        Intent o = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (o != null) {
            o.putExtra("plenty_open", "permissions").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
            startActivity(o);
        }
        finish();
        overridePendingTransition(0, 0);
    }
}
