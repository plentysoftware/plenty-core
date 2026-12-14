package org.plentysoftware.shell;

import android.content.ComponentName;
import android.content.Context;
import android.content.pm.ComponentInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.util.Log;

import java.util.HashMap;
import java.util.Map;

/**
 * Which of the app's declared parts is one of the shell's: the shell's own class, or a one-line stub of it under the
 * name a rewritten app must keep (Clock's AlarmReceiver and NightstandDream, which old alarms and the person's
 * screen-saver choice point at). Looked up once in the app's manifest, before the first unlock too. No logic here.
 */
final class PlentyParts {
    private PlentyParts() {}

    static final int RECEIVER = 0;
    static final int SERVICE = 1;
    static final int ACTIVITY = 2;

    private static final Map<String, ComponentName> FOUND = new HashMap<>();

    static synchronized ComponentName find(Context c, Class<?> base, int what) {
        ComponentName done = FOUND.get(base.getName());
        if (done != null) return done;
        ComponentName out = new ComponentName(c.getPackageName(), base.getName());
        try {
            // the direct-boot flags, so the parts are found before the first unlock too
            int flags = (what == RECEIVER ? PackageManager.GET_RECEIVERS
                : what == SERVICE ? PackageManager.GET_SERVICES : PackageManager.GET_ACTIVITIES)
                | PackageManager.MATCH_DIRECT_BOOT_AWARE | PackageManager.MATCH_DIRECT_BOOT_UNAWARE
                | PackageManager.MATCH_DISABLED_COMPONENTS;
            PackageInfo info = c.getPackageManager().getPackageInfo(c.getPackageName(), flags);
            ComponentInfo[] list = what == RECEIVER ? info.receivers : what == SERVICE ? info.services : info.activities;
            if (list != null) {
                for (ComponentInfo ci : list) {
                    try {
                        Class<?> k = Class.forName(ci.name, false, c.getClassLoader());
                        if (base.isAssignableFrom(k)) {
                            out = new ComponentName(c.getPackageName(), ci.name);
                            break;
                        }
                    } catch (Throwable ignored) {
                        // a part of another library: not ours
                    }
                }
            }
        } catch (Throwable t) {
            Log.w("PlentyParts", "the manifest couldn't be read", t);
        }
        FOUND.put(base.getName(), out);
        return out;
    }
}
