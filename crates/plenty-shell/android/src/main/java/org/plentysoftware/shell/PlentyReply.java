package org.plentysoftware.shell;

import android.app.Activity;
import android.content.ClipData;
import android.content.Intent;
import android.media.RingtoneManager;
import android.net.Uri;

import androidx.core.content.FileProvider;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;

/**
 * Answering another app that asked the app for files (`GET_CONTENT`, `PICK`, `CREATE_DOCUMENT`, the ringtone
 * picker): what it asked for, as JSON, and handing back one or more files (through the shell's `PlentyFiles`
 * provider, so the asking app may read them, or write the one it asked to make) or nothing. No logic or words here
 * (docs/SHELL.md): Rust reads the question and decides which files to give.
 */
public final class PlentyReply {
    private PlentyReply() {
    }

    /**
     * What the app was opened to answer, or "" for a plain open: {"action":"…","types":["image/*"],
     * "multiple":true,"title":"name.txt","local":true}.
     */
    public static String asked(Activity a) {
        try {
            Intent i = a.getIntent();
            if (i == null || i.getAction() == null) return "";
            String action = i.getAction();
            if (!Intent.ACTION_GET_CONTENT.equals(action) && !Intent.ACTION_PICK.equals(action)
                && !Intent.ACTION_CREATE_DOCUMENT.equals(action) && !RingtoneManager.ACTION_RINGTONE_PICKER.equals(action)
                && !Intent.ACTION_OPEN_DOCUMENT.equals(action)) return "";
            JSONObject o = new JSONObject();
            o.put("action", action);
            JSONArray types = new JSONArray();
            if (i.getType() != null) types.put(i.getType());
            String[] more = i.getStringArrayExtra(Intent.EXTRA_MIME_TYPES);
            if (more != null) for (String t : more) if (t != null) types.put(t);
            o.put("types", types);
            o.put("multiple", i.getBooleanExtra(Intent.EXTRA_ALLOW_MULTIPLE, false));
            String title = i.getStringExtra(Intent.EXTRA_TITLE);
            if (title != null) o.put("title", title);
            o.put("ringtone_type", i.getIntExtra(RingtoneManager.EXTRA_RINGTONE_TYPE, 0));
            return o.toString();
        } catch (Exception e) {
            return "";
        }
    }

    /**
     * Hands back these files to the app that asked and closes. `write`: the asking app may also write them (a file
     * it asked to make). The files must be covered by the app's `plenty_file_paths`. False when it couldn't.
     */
    public static boolean give(Activity a, String[] paths, String mime, boolean write) {
        try {
            if (paths.length == 0) return false;
            Uri[] uris = new Uri[paths.length];
            for (int n = 0; n < paths.length; n++) {
                File f = new File(paths[n]);
                if (write && !f.exists()) {
                    File parent = f.getParentFile();
                    if (parent != null) parent.mkdirs();
                    f.createNewFile();
                }
                uris[n] = FileProvider.getUriForFile(a, a.getPackageName() + ".plentyfiles", f);
            }
            Intent out = new Intent();
            out.setDataAndType(uris[0], mime);
            ClipData clip = new ClipData("files", new String[]{mime}, new ClipData.Item(uris[0]));
            for (int n = 1; n < uris.length; n++) clip.addItem(new ClipData.Item(uris[n]));
            out.setClipData(clip);
            int flags = Intent.FLAG_GRANT_READ_URI_PERMISSION;
            if (write) flags |= Intent.FLAG_GRANT_WRITE_URI_PERMISSION | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION;
            out.addFlags(flags);
            Intent asked = a.getIntent();
            if (asked != null && RingtoneManager.ACTION_RINGTONE_PICKER.equals(asked.getAction())) {
                out.putExtra(RingtoneManager.EXTRA_RINGTONE_PICKED_URI, uris[0]);
            }
            a.setResult(Activity.RESULT_OK, out);
            a.finish();
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** Hands back nothing (the person stepped back) and closes. */
    public static void cancel(Activity a) {
        try {
            a.setResult(Activity.RESULT_CANCELED);
            a.finish();
        } catch (Exception ignored) {
        }
    }
}
