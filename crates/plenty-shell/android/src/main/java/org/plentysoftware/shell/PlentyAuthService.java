package org.plentysoftware.shell;

import android.app.Service;
import android.content.Intent;
import android.os.IBinder;

/** Hands Android the Plenty account's authenticator (PlentyAuthenticator); nothing else runs here. */
public final class PlentyAuthService extends Service {
    private PlentyAuthenticator authenticator;

    @Override
    public void onCreate() {
        super.onCreate();
        authenticator = new PlentyAuthenticator(this);
    }

    @Override
    public IBinder onBind(Intent intent) {
        return android.accounts.AccountManager.ACTION_AUTHENTICATOR_INTENT.equals(intent.getAction())
            ? authenticator.getIBinder() : null;
    }
}
