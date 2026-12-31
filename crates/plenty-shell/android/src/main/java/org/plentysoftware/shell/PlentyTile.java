package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.app.PendingIntent;
import android.content.Intent;
import android.os.Build;
import android.service.quicksettings.TileService;

/**
 * The Quick Settings tile (docs/SHELL.md "Widgets, the tile and shortcuts"): tapping it opens the app. Its name and icon
 * are the app's (the service's label and icon in its manifest); the place it opens is the manifest's
 * org.plentysoftware.tile_open meta-data, if any. A tile with org.plentysoftware.tile_tap meta-data acts instead of
 * opening the app (Health's Add water): the tap key goes to the app's Rust widget hook as widget -1 (widget.rs TILE),
 * which does the job and sets the tile's line ("Added 250 mL"). No logic here.
 */
public class PlentyTile extends TileService {
    private static final String PREFS = "plenty_tile";

    /** The tile's line under its name (Clock's next alarm), kept in device-protected storage; Rust sets it. */
    public static void setLine(android.content.Context c, String line) {
        android.content.Context d = c.getApplicationContext() != null ? c.getApplicationContext() : c;
        d = d.isDeviceProtectedStorage() ? d : d.createDeviceProtectedStorageContext();
        d.getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString("line", line == null ? "" : line).apply();
        try {
            requestListeningState(c, PlentyParts.find(c, PlentyTile.class, PlentyParts.SERVICE));
        } catch (Throwable ignored) {
            // no tile added: nothing to show
        }
    }

    /**
     * Asks Android to add the app's tile to Quick Settings (Android 13 and newer show their own small question; Plenty
     * Core 0.33.0, Wallet's, Warranty's and Weather's Add the tile). The tile's name is "label" (the manifest's when
     * empty) and its icon the manifest's. The answer goes to Rust as a pick's: "added", "already", "no", "unsupported"
     * (older Android: the person adds it by editing Quick Settings) or "failed". No logic here.
     */
    public static void requestAdd(android.app.Activity a, String label, int request) {
        requestAdd(a, null, label, request);
    }

    /**
     * The same for one of the app's tiles by its class (Plenty Core 0.35.3, Talk's New text tile): the full name
     * ("org.plentysoftware.talk.NewTextTile"), the name after the package (".NewTextTile") or the bare class name
     * ("NewTextTile"). Only a tile in this app's manifest that is a PlentyTile counts; any other name answers
     * "failed". Null or empty: the app's first tile, as requestAdd(a, label, request).
     */
    public static void requestAdd(android.app.Activity a, String tile, String label, int request) {
        if (Build.VERSION.SDK_INT < 33) {
            PlentyPick.deliver(request, "unsupported");
            return;
        }
        try {
            android.content.ComponentName cn = tile == null || tile.isEmpty()
                ? PlentyParts.find(a, PlentyTile.class, PlentyParts.SERVICE) : named(a, tile);
            if (cn == null) {
                PlentyPick.deliver(request, "failed");
                return;
            }
            android.content.pm.PackageManager pm = a.getPackageManager();
            android.content.pm.ServiceInfo si = pm.getServiceInfo(cn, 0);
            CharSequence name = label != null && !label.isEmpty() ? label : si.loadLabel(pm);
            int res = si.getIconResource();
            android.graphics.drawable.Icon icon = android.graphics.drawable.Icon.createWithResource(a,
                res != 0 ? res : a.getApplicationInfo().icon);
            android.app.StatusBarManager sbm = a.getSystemService(android.app.StatusBarManager.class);
            if (sbm == null) {
                PlentyPick.deliver(request, "unsupported");
                return;
            }
            sbm.requestAddTileService(cn, name, icon, a.getMainExecutor(), result -> {
                String w;
                if (result == android.app.StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_ADDED) w = "added";
                else if (result == android.app.StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_ALREADY_ADDED) w = "already";
                else if (result == android.app.StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_NOT_ADDED) w = "no";
                else w = "failed";
                PlentyPick.deliver(request, w);
            });
        } catch (Throwable t) {
            PlentyPick.deliver(request, "failed");
        }
    }

    /** The app's tile named `tile` (full, ".Name" or "Name"), only a PlentyTile in this app's manifest; else null. */
    private static android.content.ComponentName named(android.content.Context c, String tile) {
        String pkg = c.getPackageName();
        try {
            android.content.pm.PackageInfo info = c.getPackageManager().getPackageInfo(pkg,
                android.content.pm.PackageManager.GET_SERVICES
                    | android.content.pm.PackageManager.MATCH_DISABLED_COMPONENTS);
            if (info.services == null) return null;
            for (android.content.pm.ServiceInfo si : info.services) {
                String n = si.name;
                boolean same = n.equals(tile) || (tile.startsWith(".") && n.equals(pkg + tile))
                    || (!tile.contains(".") && n.endsWith("." + tile));
                if (!same) continue;
                Class<?> k = Class.forName(n, false, c.getClassLoader());
                if (PlentyTile.class.isAssignableFrom(k)) return new android.content.ComponentName(pkg, n);
            }
        } catch (Throwable t) {
            // not found: the answer is "failed"
        }
        return null;
    }

    @Override
    public void onStartListening() {
        android.service.quicksettings.Tile t = getQsTile();
        if (t == null) return;
        android.content.Context d = isDeviceProtectedStorage() ? this : createDeviceProtectedStorageContext();
        String line = d.getSharedPreferences(PREFS, MODE_PRIVATE).getString("line", "");
        if (Build.VERSION.SDK_INT >= 29) t.setSubtitle(line == null || line.isEmpty() ? null : line);
        t.setState(android.service.quicksettings.Tile.STATE_INACTIVE);
        t.updateTile();
    }
    @Override
    public void onClick() {
        Intent o = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (o == null) return;
        String place = null;
        String tap = null;
        try {
            android.content.pm.ServiceInfo s = getPackageManager().getServiceInfo(
                new android.content.ComponentName(this, getClass()), android.content.pm.PackageManager.GET_META_DATA);
            if (s.metaData != null) {
                place = s.metaData.getString("org.plentysoftware.tile_open");
                tap = s.metaData.getString("org.plentysoftware.tile_tap");
            }
        } catch (Exception e) {
            // no place: open as it was
        }
        if (tap != null) {
            PlentyWidget.ask(getApplicationContext(), -1, tap);
            onStartListening();
            return;
        }
        if (place != null) o.putExtra("plenty_open", place);
        o.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 0, o, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        } else {
            startActivityAndCollapseCompat(o);
        }
    }

    @SuppressWarnings("deprecation")
    // called only before Android 14 (the caller checks), where the PendingIntent form doesn't exist
    @SuppressLint("StartActivityAndCollapseDeprecated")
    private void startActivityAndCollapseCompat(Intent o) {
        startActivityAndCollapse(o);
    }
}
