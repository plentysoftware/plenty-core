package org.plentysoftware.shell;

import android.accounts.Account;
import android.accounts.AccountManager;
import android.content.Context;
import android.util.Log;

import org.json.JSONObject;

/**
 * The "Plenty" account on the phone (Plenty Core 0.34.9, plenty_shell::accounts): one local account, type
 * org.plentysoftware.account, that every Plenty app signed with the family key may keep its copy of contacts under.
 * Android 16 refuses new contacts in the phone itself when the default account is a cloud one; an app's own account
 * isn't affected, and the person removes it (and everything under it) in one place, Settings › Accounts. Holds no
 * password and syncs nothing; PlentyAuthenticator answers Android for it.
 */
public final class PlentyAccounts {
    private PlentyAccounts() {}

    /** The account's type: the same in every Plenty app, so there's one Plenty account on the phone. */
    public static final String TYPE = "org.plentysoftware.account";
    /** The account's name, as Settings › Accounts shows it. */
    public static final String NAME = "Plenty";

    private static volatile String why = "";

    /** Why the last ensure gave nothing ("" when it didn't fail): plenty_shell::accounts::ensure_plenty_account. */
    public static String lastFailure() {
        return why;
    }

    /** Makes the Plenty account if it isn't there: {"name", "type"}, or "" when Android said no (why is kept). */
    public static String ensure(Context c) {
        why = "";
        try {
            AccountManager am = AccountManager.get(c);
            Account plenty = new Account(NAME, TYPE);
            boolean there = false;
            for (Account a : am.getAccountsByType(TYPE)) {
                if (NAME.equals(a.name)) there = true;
            }
            if (!there && !am.addAccountExplicitly(plenty, null, null)) {
                // made by another Plenty app at the same moment, or refused
                for (Account a : am.getAccountsByType(TYPE)) {
                    if (NAME.equals(a.name)) there = true;
                }
                if (!there) {
                    why = "Android didn't add the Plenty account";
                    Log.w("PlentyAccounts", why);
                    return "";
                }
            }
            JSONObject o = new JSONObject();
            o.put("name", NAME);
            o.put("type", TYPE);
            return o.toString();
        } catch (Exception e) {
            why = PlentyContacts.why(e);
            Log.w("PlentyAccounts", "the Plenty account couldn't be made: " + why);
            return "";
        }
    }
}
