package org.plentysoftware.shell;

import android.app.Activity;
import android.content.ComponentName;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.os.Bundle;

/**
 * Opens the app's screen afresh at a place (docs/SHELL.md "Widgets, the tile and shortcuts"), for an entry Android
 * starts by name while the app may already be open: Android's app-settings button (the old app's SettingsEntry) or a
 * plentyconnect://join link (the old app's ConnectJoinActivity). The app's main screen is one task (singleTask) that
 * never hears a second intent, so this asks for the main screen again with the place in `plenty_open` (from this
 * activity's own meta-data `org.plentysoftware.open_place`) and the link as its data, clearing the old task. The app
 * declares a one-line stub of this class under the old name, with Theme.NoDisplay. It shows nothing. No logic here.
 */
public class PlentyOpen extends Activity {
    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        Intent o = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (o != null) {
            String place = null;
            try {
                ActivityInfo info = getPackageManager().getActivityInfo(
                    new ComponentName(this, getClass()), PackageManager.GET_META_DATA);
                if (info.metaData != null) place = info.metaData.getString("org.plentysoftware.open_place");
            } catch (PackageManager.NameNotFoundException e) {
                // no place: the app opens as it was
            }
            if (place != null && !place.isEmpty()) o.putExtra("plenty_open", place);
            if (getIntent() != null && getIntent().getData() != null) o.setData(getIntent().getData());
            o.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
            startActivity(o);
        }
        finish();
        overridePendingTransition(0, 0);
    }
}
