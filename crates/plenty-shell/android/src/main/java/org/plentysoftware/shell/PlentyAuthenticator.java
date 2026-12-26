package org.plentysoftware.shell;

import android.accounts.AbstractAccountAuthenticator;
import android.accounts.Account;
import android.accounts.AccountAuthenticatorResponse;
import android.accounts.AccountManager;
import android.content.Context;
import android.os.Bundle;

/**
 * Answers Android for the Plenty account (PlentyAccounts): it has no password, no sign-in and nothing to sync, so
 * every question but removing it is "not supported". Adding one by hand from Settings › Accounts says so too: the apps
 * make it themselves.
 */
public final class PlentyAuthenticator extends AbstractAccountAuthenticator {
    public PlentyAuthenticator(Context c) {
        super(c);
    }

    private static Bundle unsupported() {
        Bundle b = new Bundle();
        b.putInt(AccountManager.KEY_ERROR_CODE, AccountManager.ERROR_CODE_UNSUPPORTED_OPERATION);
        b.putString(AccountManager.KEY_ERROR_MESSAGE, "The Plenty apps make this account themselves.");
        return b;
    }

    @Override
    public Bundle editProperties(AccountAuthenticatorResponse r, String type) {
        return unsupported();
    }

    @Override
    public Bundle addAccount(AccountAuthenticatorResponse r, String type, String tokenType, String[] features,
            Bundle options) {
        return unsupported();
    }

    @Override
    public Bundle confirmCredentials(AccountAuthenticatorResponse r, Account a, Bundle options) {
        return unsupported();
    }

    @Override
    public Bundle getAuthToken(AccountAuthenticatorResponse r, Account a, String tokenType, Bundle options) {
        return unsupported();
    }

    @Override
    public String getAuthTokenLabel(String tokenType) {
        return null;
    }

    @Override
    public Bundle updateCredentials(AccountAuthenticatorResponse r, Account a, String tokenType, Bundle options) {
        return unsupported();
    }

    @Override
    public Bundle hasFeatures(AccountAuthenticatorResponse r, Account a, String[] features) {
        Bundle b = new Bundle();
        b.putBoolean(AccountManager.KEY_BOOLEAN_RESULT, false);
        return b;
    }
}
