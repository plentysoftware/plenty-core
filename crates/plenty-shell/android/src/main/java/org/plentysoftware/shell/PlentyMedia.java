package org.plentysoftware.shell;

import android.app.WallpaperManager;
import android.content.ContentUris;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.ImageDecoder;
import android.media.MediaScannerConnection;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.provider.MediaStore;
import android.util.Size;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Photos and videos through Android's media index (plenty_shell::media), for Plenty Gallery and any app that shows
 * the phone's pictures: the list of every photo and video, a thumbnail, a picture decoded to a size by the phone's
 * own decoders (HEIC, AVIF and the rest where the phone has them), saving into Pictures or Movies, telling the index a
 * file changed, setting the wallpaper, and playing a video in PlentyVideo. No logic here: Rust reads the list,
 * chooses what to show and checks every size.
 */
public final class PlentyMedia {
    private PlentyMedia() {}

    private static final int MAX_ITEMS = 200_000;

    /** Every photo and video the index knows, as JSON (see media::read_list); "" if the index can't be read. */
    public static String list(Context c) {
        JSONArray out = new JSONArray();
        Uri files = MediaStore.Files.getContentUri("external");
        String[] cols = {
            MediaStore.Files.FileColumns._ID, MediaStore.MediaColumns.DATA, MediaStore.MediaColumns.DISPLAY_NAME,
            MediaStore.MediaColumns.DATE_MODIFIED, MediaStore.MediaColumns.DATE_TAKEN, MediaStore.MediaColumns.SIZE,
            MediaStore.MediaColumns.MIME_TYPE, MediaStore.Files.FileColumns.MEDIA_TYPE, MediaStore.MediaColumns.DURATION,
            MediaStore.MediaColumns.WIDTH, MediaStore.MediaColumns.HEIGHT, MediaStore.MediaColumns.ORIENTATION,
        };
        String where = MediaStore.Files.FileColumns.MEDIA_TYPE + " IN (1, 3)";
        try (Cursor cur = c.getContentResolver().query(files, cols, where, null, null)) {
            if (cur == null) return "";
            int n = 0;
            while (cur.moveToNext() && n++ < MAX_ITEMS) {
                String path = cur.getString(1);
                if (path == null) continue;
                JSONObject o = new JSONObject();
                o.put("id", cur.getLong(0));
                o.put("path", path);
                o.put("name", cur.getString(2) == null ? "" : cur.getString(2));
                o.put("modified", cur.getLong(3) * 1000L);
                o.put("taken", cur.isNull(4) ? 0L : cur.getLong(4));
                o.put("size", cur.getLong(5));
                o.put("mime", cur.getString(6) == null ? "" : cur.getString(6));
                o.put("video", cur.getInt(7) == 3);
                o.put("duration", cur.isNull(8) ? 0L : cur.getLong(8));
                o.put("width", cur.getInt(9));
                o.put("height", cur.getInt(10));
                o.put("orientation", cur.isNull(11) ? 0 : cur.getInt(11));
                out.put(o);
            }
        } catch (Throwable t) {
            return "";
        }
        return out.toString();
    }

    private static Uri uriOf(long id, boolean video) {
        Uri base = video ? MediaStore.Video.Media.EXTERNAL_CONTENT_URI : MediaStore.Images.Media.EXTERNAL_CONTENT_URI;
        return ContentUris.withAppendedId(base, id);
    }

    /** A thumbnail about `size` pixels on its short side, as JPEG bytes; null if the phone can't make one. */
    public static byte[] thumbnail(Context c, long id, boolean video, int size) {
        try {
            Bitmap b;
            if (Build.VERSION.SDK_INT >= 29) {
                b = c.getContentResolver().loadThumbnail(uriOf(id, video), new Size(size, size), null);
            } else if (video) {
                b = MediaStore.Video.Thumbnails.getThumbnail(c.getContentResolver(), id, MediaStore.Video.Thumbnails.MINI_KIND, null);
            } else {
                b = MediaStore.Images.Thumbnails.getThumbnail(c.getContentResolver(), id, MediaStore.Images.Thumbnails.MINI_KIND, null);
            }
            if (b == null) return null;
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            b.compress(Bitmap.CompressFormat.JPEG, 85, out);
            b.recycle();
            return out.toByteArray();
        } catch (Throwable t) {
            return null;
        }
    }

    /**
     * A picture decoded by the phone, at most `maxSide` pixels on its long side, upright: width, height, then ARGB
     * pixels row by row; null if the phone can't decode it.
     */
    public static int[] picture(Context c, String path, int maxSide) {
        try {
            Bitmap b;
            if (Build.VERSION.SDK_INT >= 28) {
                ImageDecoder.Source src = ImageDecoder.createSource(new File(path));
                b = ImageDecoder.decodeBitmap(src, (decoder, info, s) -> {
                    int w = info.getSize().getWidth(), h = info.getSize().getHeight();
                    int big = Math.max(w, h);
                    if (big > maxSide) {
                        float k = maxSide / (float) big;
                        decoder.setTargetSize(Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k)));
                    }
                    decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                });
            } else {
                BitmapFactory.Options o = new BitmapFactory.Options();
                o.inJustDecodeBounds = true;
                BitmapFactory.decodeFile(path, o);
                int sample = 1;
                while (Math.max(o.outWidth, o.outHeight) / (sample * 2) >= maxSide) sample *= 2;
                o = new BitmapFactory.Options();
                o.inSampleSize = sample;
                b = BitmapFactory.decodeFile(path, o);
            }
            if (b == null) return null;
            if (b.getConfig() != Bitmap.Config.ARGB_8888) {
                Bitmap copy = b.copy(Bitmap.Config.ARGB_8888, false);
                b.recycle();
                b = copy;
            }
            int w = b.getWidth(), h = b.getHeight();
            if ((long) w * h > 40_000_000L) return null;
            int[] out = new int[2 + w * h];
            out[0] = w;
            out[1] = h;
            b.getPixels(out, 2, w, 0, 0, w, h);
            b.recycle();
            return out;
        } catch (Throwable t) {
            return null;
        }
    }

    /**
     * Saves a copy of `source` (a file in the app's own folders) as `name` in Pictures or Movies under `folder`
     * ("Plenty Gallery/Received"), or in `folder` itself when it starts with Pictures/, Movies/ or DCIM/ ("Pictures/Shared
     * with me", where videos go too); a name already there gets " (2)" and so on, nothing is replaced.
     * Its path, or "" if it couldn't be saved.
     */
    public static String save(Context c, String source, String name, String mime, String folder, boolean video) {
        String top = video ? Environment.DIRECTORY_MOVIES : Environment.DIRECTORY_PICTURES;
        boolean full = folder.startsWith("Pictures/") || folder.startsWith("Movies/") || folder.startsWith("DCIM/");
        String rel = full ? folder : top + "/" + folder;
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                ContentValues v = new ContentValues();
                v.put(MediaStore.MediaColumns.DISPLAY_NAME, name);
                v.put(MediaStore.MediaColumns.MIME_TYPE, mime);
                v.put(MediaStore.MediaColumns.RELATIVE_PATH, rel);
                v.put(MediaStore.MediaColumns.IS_PENDING, 1);
                Uri col = video ? MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
                    : MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY);
                Uri uri = c.getContentResolver().insert(col, v);
                if (uri == null) return "";
                try (InputStream in = new FileInputStream(source); OutputStream out = c.getContentResolver().openOutputStream(uri)) {
                    if (out == null) throw new java.io.IOException("no output");
                    byte[] buf = new byte[256 * 1024];
                    int n;
                    while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                } catch (Throwable t) {
                    c.getContentResolver().delete(uri, null, null);
                    return "";
                }
                ContentValues done = new ContentValues();
                done.put(MediaStore.MediaColumns.IS_PENDING, 0);
                c.getContentResolver().update(uri, done, null, null);
                try (Cursor cur = c.getContentResolver().query(uri, new String[] {MediaStore.MediaColumns.DATA}, null, null, null)) {
                    if (cur != null && cur.moveToFirst()) return cur.getString(0);
                }
                return "";
            }
            @SuppressWarnings("deprecation")
            File dir = new File(Environment.getExternalStorageDirectory(), rel);
            if (!dir.isDirectory() && !dir.mkdirs()) return "";
            int dot = name.lastIndexOf('.');
            String base = dot > 0 ? name.substring(0, dot) : name, ext = dot > 0 ? name.substring(dot) : "";
            File out = new File(dir, name);
            for (int i = 2; out.exists(); i++) out = new File(dir, base + " (" + i + ")" + ext);
            try (InputStream in = new FileInputStream(source); OutputStream o = new java.io.FileOutputStream(out)) {
                byte[] buf = new byte[256 * 1024];
                int n;
                while ((n = in.read(buf)) > 0) o.write(buf, 0, n);
            }
            MediaScannerConnection.scanFile(c, new String[] {out.getPath()}, new String[] {mime}, null);
            return out.getPath();
        } catch (Throwable t) {
            return "";
        }
    }

    /** Tells the index these files changed, came or went. */
    public static void scan(Context c, String[] paths) {
        try {
            MediaScannerConnection.scanFile(c.getApplicationContext(), paths, null, null);
        } catch (Throwable ignored) {
        }
    }

    /** Sets the wallpaper from a picture file: which 1 the home screen, 2 the lock screen, 3 both. */
    public static boolean wallpaper(Context c, String path, int which) {
        try (InputStream in = new FileInputStream(path)) {
            int flags = 0;
            if ((which & 1) != 0) flags |= WallpaperManager.FLAG_SYSTEM;
            if ((which & 2) != 0) flags |= WallpaperManager.FLAG_LOCK;
            WallpaperManager.getInstance(c).setStream(in, null, true, flags);
            return true;
        } catch (Throwable t) {
            return false;
        }
    }

    /** Plays a video in PlentyVideo, full screen. */
    public static boolean play(Context c, String path, String title, float speed, boolean loop, boolean mute, int startMs) {
        try {
            Intent i = new Intent(c, PlentyVideo.class);
            i.putExtra("path", path);
            i.putExtra("title", title);
            i.putExtra("speed", speed);
            i.putExtra("loop", loop);
            i.putExtra("mute", mute);
            i.putExtra("start", startMs);
            if (!(c instanceof android.app.Activity)) i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            c.startActivity(i);
            return true;
        } catch (Throwable t) {
            return false;
        }
    }

    /** Free room on the phone's storage (bytes), or -1. */
    public static long freeSpace() {
        try {
            return new android.os.StatFs(Environment.getExternalStorageDirectory().getPath()).getAvailableBytes();
        } catch (Throwable t) {
            return -1;
        }
    }

    /** On a connection that isn't metered (Wi-Fi, Ethernet): big downloads wait for one unless the person allows mobile data. */
    public static boolean unmetered(Context c) {
        try {
            android.net.ConnectivityManager cm = (android.net.ConnectivityManager) c.getSystemService(Context.CONNECTIVITY_SERVICE);
            return cm != null && cm.getActiveNetwork() != null && !cm.isActiveNetworkMetered();
        } catch (Throwable t) {
            return false;
        }
    }

    /** Where the last video stopped (ms), for Pick up where you left off. */
    public static int lastPosition() {
        return PlentyVideo.lastPosition;
    }
}
