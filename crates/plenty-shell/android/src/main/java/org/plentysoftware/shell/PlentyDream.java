package org.plentysoftware.shell;

import android.content.ComponentName;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.service.dreams.DreamService;
import android.util.Log;

/**
 * The phone's screen saver (docs/SHELL.md "Screen saver and the screen"): when the phone starts dreaming, this opens
 * the app at its nightstand place (the manifest's org.plentysoftware.dream_open meta-data, else "nightstand"), which
 * shows over the lock screen with plenty_shell::screen. No logic here. Not final: an app that must keep an older
 * screen saver name (Clock's NightstandDream, which the person's choice points at) declares a one-line subclass.
 */
public class PlentyDream extends DreamService {
    @Override
    public void onAttachedToWindow() {
        super.onAttachedToWindow();
        setInteractive(false);
        setFullscreen(true);
    }

    @Override
    public void onDreamingStarted() {
        super.onDreamingStarted();
        String place = "nightstand";
        try {
            ServiceInfo s = getPackageManager().getServiceInfo(new ComponentName(this, getClass()), PackageManager.GET_META_DATA);
            if (s.metaData != null && s.metaData.getString("org.plentysoftware.dream_open") != null) {
                place = s.metaData.getString("org.plentysoftware.dream_open");
            }
        } catch (Exception ignored) {
            // the usual place
        }
        Intent o = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (o != null) {
            o.putExtra("plenty_open", place);
            o.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            try {
                startActivity(o);
            } catch (Throwable t) {
                Log.w("PlentyDream", "the app couldn't be opened", t);
            }
        }
        finish();
    }
}
