package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.Manifest;
import android.app.Activity;
import android.app.usage.StorageStatsManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.media.MediaScannerConnection;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.StatFs;
import android.os.storage.StorageManager;
import android.os.storage.StorageVolume;
import android.provider.Settings;

import androidx.core.content.FileProvider;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.util.List;
import java.util.Locale;

/**
 * The phone's storage for a file manager (branch `files-core`, Plenty Files): whether All files access is allowed and
 * Android's page to allow it, the storage places mounted now, telling Android's media index a file changed, Android's
 * storage, default-app and "Clear temporary app files" pages, installing an APK, and opening or sharing any file on
 * the phone with another app. Android's storage and package services are Java only. No logic or words here
 * (docs/SHELL.md): Rust reads the places' JSON and decides what to show.
 */
public final class PlentyStorage {
    private PlentyStorage() {
    }

    /** Whether the app may read and change every file (Android 11+: All files access; older: the storage permission). */
    public static boolean allFilesAllowed(Context c) {
        if (Build.VERSION.SDK_INT >= 30) return Environment.isExternalStorageManager();
        return c.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED;
    }

    /** Android's page (or question, before Android 11) to allow All files access. */
    public static boolean askAllFiles(Activity a) {
        try {
            if (Build.VERSION.SDK_INT >= 30) {
                try {
                    Intent i = new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                        Uri.parse("package:" + a.getPackageName()));
                    a.startActivity(i);
                } catch (Exception e) {
                    a.startActivity(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION));
                }
            } else {
                a.requestPermissions(new String[]{Manifest.permission.READ_EXTERNAL_STORAGE,
                    Manifest.permission.WRITE_EXTERNAL_STORAGE}, 7301);
            }
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    private static long[] space(File dir) {
        try {
            StatFs s = new StatFs(dir.getAbsolutePath());
            return new long[]{s.getTotalBytes(), s.getAvailableBytes()};
        } catch (Exception e) {
            return new long[]{dir.getTotalSpace(), dir.getFreeSpace()};
        }
    }

    /**
     * The storage places mounted now, as JSON: [{"primary":true,"description":"…","path":"…","volume":"…",
     * "total":n,"free":n,"state":"mounted"}]. Rust decides which is an SD card or a USB drive.
     */
    public static String places(Context c) {
        JSONArray out = new JSONArray();
        try {
            StorageManager sm = (StorageManager) c.getSystemService(Context.STORAGE_SERVICE);
            List<StorageVolume> volumes = sm.getStorageVolumes();
            for (StorageVolume v : volumes) {
                String state = v.getState();
                File dir = null;
                if (Build.VERSION.SDK_INT >= 30) dir = v.getDirectory();
                else if (v.isPrimary()) dir = Environment.getExternalStorageDirectory();
                else if (v.getUuid() != null) dir = new File("/storage/" + v.getUuid());
                if (dir == null) continue;
                long[] s = space(dir);
                if (v.isPrimary()) {
                    try {
                        StorageStatsManager ssm = (StorageStatsManager) c.getSystemService(Context.STORAGE_STATS_SERVICE);
                        s = new long[]{ssm.getTotalBytes(StorageManager.UUID_DEFAULT), ssm.getFreeBytes(StorageManager.UUID_DEFAULT)};
                    } catch (Exception e) {
                        // StatFs's answer stands
                    }
                }
                String desc = "";
                try {
                    desc = v.getDescription(c);
                } catch (Exception e) {
                    // no description
                }
                JSONObject o = new JSONObject();
                o.put("primary", v.isPrimary());
                o.put("description", desc == null ? "" : desc);
                o.put("path", dir.getAbsolutePath());
                o.put("volume", v.isPrimary() ? "external_primary" : (v.getUuid() == null ? "" : v.getUuid().toLowerCase(Locale.US)));
                o.put("total", s[0]);
                o.put("free", s[1]);
                o.put("state", state == null ? "" : state);
                o.put("removable", v.isRemovable());
                out.put(o);
            }
        } catch (Exception e) {
            // an empty list: Rust falls back to this phone's own storage
        }
        return out.toString();
    }

    /** Tells Android's media index these files changed or went (the gallery and music apps then see it). */
    public static void scan(Context c, String[] paths) {
        try {
            MediaScannerConnection.scanFile(c.getApplicationContext(), paths, null, null);
        } catch (Exception e) {
            // the index catches up by itself later
        }
    }

    /** One of Android's pages: "storage" (Eject safely), "defaults" (default apps), "clear_cache" (temporary files). */
    // clear_cache is guarded by isExternalStorageManager(); kept in case Lint reads only the manifest for MANAGE_EXTERNAL_STORAGE
    @SuppressLint("MissingPermission")
    public static boolean openPage(Activity a, String page) {
        try {
            Intent i;
            switch (page) {
                case "defaults":
                    i = new Intent(Settings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS);
                    break;
                case "clear_cache":
                    if (Build.VERSION.SDK_INT < 30 || !android.os.Environment.isExternalStorageManager()) return false;
                    i = new Intent(StorageManager.ACTION_CLEAR_APP_CACHE);
                    a.startActivityForResult(i, 7302);
                    return true;
                default:
                    i = new Intent(Settings.ACTION_INTERNAL_STORAGE_SETTINGS);
            }
            a.startActivity(i);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    private static Uri uri(Context c, String path) {
        return FileProvider.getUriForFile(c, c.getPackageName() + ".plentyfiles", new File(path));
    }

    /**
     * Opens a file on the phone in another app (VIEW, or EDIT when `edit`), always through Android's chooser when
     * `choose` (Open with). The app's own `plenty_file_paths` must cover the file. False when no app opens it.
     */
    public static boolean open(Activity a, String path, String mime, boolean edit, boolean choose) {
        try {
            Intent i = new Intent(edit ? Intent.ACTION_EDIT : Intent.ACTION_VIEW);
            i.setDataAndType(uri(a, path), mime);
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | (edit ? Intent.FLAG_GRANT_WRITE_URI_PERMISSION : 0));
            a.startActivity(choose ? Intent.createChooser(i, null) : i);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** Installs an APK on the phone (Android asks first, and may ask to allow installing from this app). */
    public static boolean install(Activity a, String path) {
        return open(a, path, "application/vnd.android.package-archive", false, false);
    }

    /** Shares files on the phone (Android's share sheet), read straight from where they are. */
    public static boolean share(Activity a, String[] paths, String mime) {
        try {
            java.util.ArrayList<Uri> uris = new java.util.ArrayList<>();
            for (String p : paths) uris.add(uri(a, p));
            Intent i;
            if (uris.size() == 1) {
                i = new Intent(Intent.ACTION_SEND);
                i.putExtra(Intent.EXTRA_STREAM, uris.get(0));
            } else {
                i = new Intent(Intent.ACTION_SEND_MULTIPLE);
                i.putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris);
            }
            i.setType(mime);
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            a.startActivity(Intent.createChooser(i, null));
            return true;
        } catch (Exception e) {
            return false;
        }
    }
}
