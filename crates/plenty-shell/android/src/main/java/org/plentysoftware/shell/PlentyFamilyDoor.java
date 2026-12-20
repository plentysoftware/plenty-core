package org.plentysoftware.shell;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ResolveInfo;
import java.util.ArrayList;
import java.util.List;

/**
 * The family door's sign (Plenty Core 0.34.0, plan 1.4): every Plenty app's shell declares this receiver for
 * {@link #ACTION}, behind the signature permission org.plentysoftware.permission.FAMILY, so another Plenty app finds
 * it even before Core's list names it. It receives nothing: it is only there to be found. Rust asks {@link #found}.
 */
public final class PlentyFamilyDoor extends BroadcastReceiver {
    /** The action every Plenty app answers. */
    public static final String ACTION = "org.plentysoftware.action.FAMILY_DOOR";

    @Override
    public void onReceive(Context context, Intent intent) {
        // nothing: the receiver is a sign, not a door
    }

    /** The packages that declare the family door (this app's own included), or none. Never throws. */
    public static String[] found(Context c) {
        try {
            List<ResolveInfo> all = c.getPackageManager().queryBroadcastReceivers(new Intent(ACTION), 0);
            ArrayList<String> out = new ArrayList<>();
            for (ResolveInfo r : all) {
                if (r.activityInfo != null && !out.contains(r.activityInfo.packageName)) {
                    out.add(r.activityInfo.packageName);
                }
            }
            return out.toArray(new String[0]);
        } catch (Throwable t) {
            return new String[0];
        }
    }
}
