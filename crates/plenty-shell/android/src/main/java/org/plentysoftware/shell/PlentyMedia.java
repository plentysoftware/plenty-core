package org.plentysoftware.shell;

import android.annotation.SuppressLint;

import android.app.WallpaperManager;
import android.content.ContentUris;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.ImageDecoder;
import android.media.MediaCodec;
import android.media.MediaExtractor;
import android.media.MediaFormat;
import android.media.MediaMetadataRetriever;
import android.media.MediaMuxer;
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
import java.nio.ByteBuffer;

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
     * with me", where videos go too); a name already there gets " (2)" and so on, nothing is replaced. A folder starting
     * Documents/ or Download/ takes any file, such as a PDF (Plenty Camera's "Documents/Scans").
     * Its path, or "" if it couldn't be saved.
     */
    public static String save(Context c, String source, String name, String mime, String folder, boolean video) {
        String top = video ? Environment.DIRECTORY_MOVIES : Environment.DIRECTORY_PICTURES;
        boolean files = folder.startsWith("Documents/") || folder.startsWith("Download/");
        boolean full = files || folder.startsWith("Pictures/") || folder.startsWith("Movies/") || folder.startsWith("DCIM/");
        String rel = full ? folder : top + "/" + folder;
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                ContentValues v = new ContentValues();
                v.put(MediaStore.MediaColumns.DISPLAY_NAME, name);
                v.put(MediaStore.MediaColumns.MIME_TYPE, mime);
                v.put(MediaStore.MediaColumns.RELATIVE_PATH, rel);
                v.put(MediaStore.MediaColumns.IS_PENDING, 1);
                Uri col = files ? MediaStore.Files.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
                    : video ? MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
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
    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    public static boolean wallpaper(Context c, String path, int which) {
        if (c.checkSelfPermission(android.Manifest.permission.SET_WALLPAPER) != android.content.pm.PackageManager.PERMISSION_GRANTED) return false;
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

    /** A video's length (ms), whether it has sound (1 or 0), how it's turned (degrees), its width and height; null if it can't be read. */
    public static long[] videoInfo(String path) {
        MediaMetadataRetriever r = new MediaMetadataRetriever();
        try {
            r.setDataSource(path);
            long[] out = new long[5];
            out[0] = number(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION));
            out[1] = "yes".equals(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_HAS_AUDIO)) ? 1 : 0;
            out[2] = number(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION));
            out[3] = number(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH));
            out[4] = number(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT));
            return out;
        } catch (Throwable t) {
            return null;
        } finally {
            try { r.release(); } catch (Throwable ignored) { }
        }
    }

    private static long number(String s) {
        try { return s == null ? 0 : Long.parseLong(s.trim()); } catch (NumberFormatException e) { return 0; }
    }

    /** One moment of a video (at `ms`) as a picture at most `maxSide` on its long side, upright: width, height, then ARGB pixels; null if it can't be had. */
    public static int[] frame(String path, long ms, int maxSide) {
        MediaMetadataRetriever r = new MediaMetadataRetriever();
        try {
            r.setDataSource(path);
            long us = Math.max(0, ms) * 1000L;
            Bitmap b = r.getFrameAtTime(us, MediaMetadataRetriever.OPTION_CLOSEST);
            if (b == null) b = r.getFrameAtTime(us, MediaMetadataRetriever.OPTION_CLOSEST_SYNC);
            if (b == null) return null;
            int w = b.getWidth(), h = b.getHeight(), big = Math.max(w, h);
            if (big > maxSide) {
                float k = maxSide / (float) big;
                Bitmap s = Bitmap.createScaledBitmap(b, Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k)), true);
                if (s != b) b.recycle();
                b = s;
            }
            if (b.getConfig() != Bitmap.Config.ARGB_8888) {
                Bitmap copy = b.copy(Bitmap.Config.ARGB_8888, false);
                b.recycle();
                b = copy;
            }
            w = b.getWidth();
            h = b.getHeight();
            int[] out = new int[2 + w * h];
            out[0] = w;
            out[1] = h;
            b.getPixels(out, 2, w, 0, 0, w, h);
            b.recycle();
            return out;
        } catch (Throwable t) {
            return null;
        } finally {
            try { r.release(); } catch (Throwable ignored) { }
        }
    }

    /**
     * Makes a new video from part of one (Plenty Gallery's video editor): from `startMs` to `endMs` (0: the end),
     * without its sound when `mute`, turned `degrees` more (the turn is kept in the file, so every player shows it).
     * The samples are copied as they are, never encoded again, so the start moves back to the nearest moment before
     * it that a player can start from. "" when it worked, else the problem's name (the half-made file is deleted).
     */
    public static String trim(String source, String out, long startMs, long endMs, boolean mute, int degrees) {
        MediaExtractor ex = new MediaExtractor();
        MediaMuxer mux = null;
        boolean started = false;
        try {
            ex.setDataSource(source);
            int n = ex.getTrackCount();
            int[] map = new int[n];
            java.util.Arrays.fill(map, -1);
            mux = new MediaMuxer(out, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
            int size = 1 << 20;
            int kept = 0;
            for (int i = 0; i < n; i++) {
                MediaFormat f = ex.getTrackFormat(i);
                String mime = f.getString(MediaFormat.KEY_MIME);
                if (mime == null) continue;
                boolean audio = mime.startsWith("audio/");
                if (!audio && !mime.startsWith("video/")) continue;
                if (audio && mute) continue;
                ex.selectTrack(i);
                map[i] = mux.addTrack(f);
                kept++;
                if (f.containsKey(MediaFormat.KEY_MAX_INPUT_SIZE)) size = Math.max(size, f.getInteger(MediaFormat.KEY_MAX_INPUT_SIZE));
            }
            if (kept == 0) throw new IllegalStateException("no tracks");
            long[] info = videoInfo(source);
            int turned = (int) ((((info == null ? 0 : info[2]) + degrees) % 360 + 360) % 360);
            mux.setOrientationHint(turned);
            mux.start();
            started = true;
            ByteBuffer buf = ByteBuffer.allocate(size);
            MediaCodec.BufferInfo bi = new MediaCodec.BufferInfo();
            long startUs = Math.max(0, startMs) * 1000L;
            long endUs = endMs > 0 ? endMs * 1000L : Long.MAX_VALUE;
            ex.seekTo(startUs, MediaExtractor.SEEK_TO_PREVIOUS_SYNC);
            long first = -1;
            while (true) {
                int t = ex.getSampleTrackIndex();
                if (t < 0) break;
                long time = ex.getSampleTime();
                if (time > endUs) {
                    ex.unselectTrack(t);
                    continue;
                }
                bi.offset = 0;
                bi.size = ex.readSampleData(buf, 0);
                if (bi.size < 0) break;
                if (first < 0) first = time;
                bi.presentationTimeUs = Math.max(0, time - first);
                bi.flags = (ex.getSampleFlags() & MediaExtractor.SAMPLE_FLAG_SYNC) != 0 ? MediaCodec.BUFFER_FLAG_KEY_FRAME : 0;
                if (t < map.length && map[t] >= 0) mux.writeSampleData(map[t], buf, bi);
                ex.advance();
            }
            started = false;
            mux.stop();
            return "";
        } catch (Throwable e) {
            new File(out).delete();
            String m = e.getClass().getSimpleName();
            return m.isEmpty() ? "error" : m;
        } finally {
            try { ex.release(); } catch (Throwable ignored) { }
            if (mux != null) {
                try { if (started) mux.stop(); } catch (Throwable ignored) { }
                try { mux.release(); } catch (Throwable ignored) { }
            }
        }
    }

    /** A picture file made small for a widget (at most `maxSide`, upright), or null. */
    static Bitmap small(String path, int maxSide) {
        int[] px = picture(null, path, maxSide);
        if (px == null || px.length < 2) return null;
        return Bitmap.createBitmap(px, 2, px[0], px[0], px[1], Bitmap.Config.ARGB_8888);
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
    // checked above (checkSelfPermission); Lint still wants the library's own manifest to declare it, which each app that uses this does
    @SuppressLint("MissingPermission")
    public static boolean unmetered(Context c) {
        if (c.checkSelfPermission(android.Manifest.permission.ACCESS_NETWORK_STATE) != android.content.pm.PackageManager.PERMISSION_GRANTED) return false;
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
