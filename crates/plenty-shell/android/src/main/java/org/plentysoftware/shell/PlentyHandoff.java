package org.plentysoftware.shell;

import android.app.Activity;
import android.content.Intent;
import android.net.wifi.WifiNetworkSuggestion;
import android.os.Build;
import android.provider.CalendarContract;
import android.provider.ContactsContract;
import android.provider.Settings;
import android.util.Log;

import java.util.ArrayList;

/**
 * Handing a code's details to another app's own screen (plenty_shell::handoff; Plenty Code Scanner): Wi-Fi through
 * Android's "add networks" question (Android 11 and newer), a new contact and a new event through Android's insert
 * screens (Plenty Contacts and Plenty Calendar answer them when they're on the phone). The person confirms each
 * one there. No logic here.
 */
public final class PlentyHandoff {
    static final String TAG = "PlentyHandoff";

    private PlentyHandoff() {}

    /** True when Android's question opened; false on older phones (the app copies the password and opens Wi-Fi). */
    public static boolean wifi(Activity a, String ssid, String password, boolean wpa3, boolean hidden) {
        if (Build.VERSION.SDK_INT < 30) return false;
        try {
            WifiNetworkSuggestion.Builder b = new WifiNetworkSuggestion.Builder().setSsid(ssid).setIsHiddenSsid(hidden);
            if (password != null && !password.isEmpty()) {
                if (wpa3) b.setWpa3Passphrase(password);
                else b.setWpa2Passphrase(password);
            }
            ArrayList<WifiNetworkSuggestion> list = new ArrayList<>();
            list.add(b.build());
            Intent i = new Intent(Settings.ACTION_WIFI_ADD_NETWORKS);
            i.putParcelableArrayListExtra(Settings.EXTRA_WIFI_NETWORK_LIST, list);
            a.startActivity(i);
            return true;
        } catch (Throwable t) {
            Log.w(TAG, "Wi-Fi question couldn't open", t);
            return false;
        }
    }

    public static boolean contact(Activity a, String name, String phone, String email, String work, String address) {
        try {
            Intent i = new Intent(ContactsContract.Intents.Insert.ACTION);
            i.setType(ContactsContract.RawContacts.CONTENT_TYPE);
            if (!name.isEmpty()) i.putExtra(ContactsContract.Intents.Insert.NAME, name);
            if (!phone.isEmpty()) i.putExtra(ContactsContract.Intents.Insert.PHONE, phone);
            if (!email.isEmpty()) i.putExtra(ContactsContract.Intents.Insert.EMAIL, email);
            if (!work.isEmpty()) i.putExtra(ContactsContract.Intents.Insert.COMPANY, work);
            if (!address.isEmpty()) i.putExtra(ContactsContract.Intents.Insert.POSTAL, address);
            a.startActivity(i);
            return true;
        } catch (Throwable t) {
            Log.w(TAG, "contacts couldn't open", t);
            return false;
        }
    }

    public static boolean event(Activity a, String title, long start, long end, boolean allDay, String place, String notes) {
        try {
            Intent i = new Intent(Intent.ACTION_INSERT).setData(CalendarContract.Events.CONTENT_URI);
            i.putExtra(CalendarContract.Events.TITLE, title);
            if (start > 0) i.putExtra(CalendarContract.EXTRA_EVENT_BEGIN_TIME, start);
            if (end > 0) i.putExtra(CalendarContract.EXTRA_EVENT_END_TIME, end);
            i.putExtra(CalendarContract.EXTRA_EVENT_ALL_DAY, allDay);
            if (!place.isEmpty()) i.putExtra(CalendarContract.Events.EVENT_LOCATION, place);
            if (!notes.isEmpty()) i.putExtra(CalendarContract.Events.DESCRIPTION, notes);
            a.startActivity(i);
            return true;
        } catch (Throwable t) {
            Log.w(TAG, "the calendar couldn't open", t);
            return false;
        }
    }
}
