package org.plentysoftware.shell;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.util.Log;

import com.journeyapps.barcodescanner.ScanIntentResult;
import com.journeyapps.barcodescanner.ScanOptions;

/**
 * Android's own pickers (a file to open, a file to make, a folder) and the camera for a QR code or any barcode, whose answer only comes back to an activity: Rust
 * starts this with the kind of pick, and this hands the chosen address (or nothing) straight back to Rust. No logic
 * here (docs/SHELL.md).
 */
public final class PlentyPick extends Activity {
    private static native void picked(int request, String uri);

    private int request;
    private String kind;
    /** Where the camera app puts a photo (kind "photo"), in the shell's cache/plenty folder. */
    private java.io.File photo;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        Intent in = getIntent();
        request = in.getIntExtra("request", 0);
        kind = in.getStringExtra("kind");
        try {
            PlentyRust.load(this);
        } catch (Throwable t) {
            Log.w("PlentyPick", "the app's Rust library couldn't be loaded", t);
            finish();
            return;
        }
        if (saved != null) return; // the picker is already open (the screen turned)
        String mime = in.getStringExtra("mime");
        Intent i;
        if ("code".equals(kind)) {
            // as the Kotlin apps scan: QR codes only, the app's prompt, no beep, any way up
            ScanOptions o = new ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                .setPrompt(in.getStringExtra("prompt")).setBeepEnabled(false).setOrientationLocked(false);
            i = o.createScanIntent(this);
        } else if ("barcode".equals(kind)) {
            // any barcode (Plenty Wallet): every format the scanner reads, as Wallet 0.20.4 scanned
            ScanOptions o = new ScanOptions().setPrompt(in.getStringExtra("prompt")).setBeepEnabled(false)
                .setOrientationLocked(false);
            i = o.createScanIntent(this);
        } else if ("unlock".equals(kind)) {
            // unlocking one thing on Android 8 and 9: the phone's own confirm-your-PIN screen
            android.app.KeyguardManager km = getSystemService(android.app.KeyguardManager.class);
            i = km == null ? null : km.createConfirmDeviceCredentialIntent(in.getStringExtra("title"), in.getStringExtra("subtitle"));
            if (i == null) {
                answer("-1");
                return;
            }
        } else if ("joinonce".equals(kind)) {
            // another Plenty app's join-once screen (the Kotlin Plenty Connect's "Join all my apps")
            i = new Intent("org.plentysoftware.connect.JOIN_ONCE").setPackage(in.getStringExtra("package"))
                .putExtra("plenty_connect_link", in.getStringExtra("link"))
                .putExtra("plenty_connect_device_name", in.getStringExtra("device"));
        } else if ("sound".equals(kind)) {
            // Android's own sound picker: the phone's default offered, silence not
            i = new Intent(android.media.RingtoneManager.ACTION_RINGTONE_PICKER)
                .putExtra(android.media.RingtoneManager.EXTRA_RINGTONE_TYPE, in.getIntExtra("type", 4))
                .putExtra(android.media.RingtoneManager.EXTRA_RINGTONE_SHOW_DEFAULT, true)
                .putExtra(android.media.RingtoneManager.EXTRA_RINGTONE_SHOW_SILENT, false);
            String current = in.getStringExtra("current");
            if (current != null && !current.isEmpty()) {
                i.putExtra(android.media.RingtoneManager.EXTRA_RINGTONE_EXISTING_URI, Uri.parse(current));
            }
        } else if ("soundfile".equals(kind)) {
            i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("audio/*");
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        } else if ("photo".equals(kind)) {
            // the phone's own camera app takes it into our cache folder, shared with it through PlentyFiles
            java.io.File dir = new java.io.File(getCacheDir(), "plenty");
            dir.mkdirs();
            photo = new java.io.File(dir, "camera-" + request + ".jpg");
            Uri out = androidx.core.content.FileProvider.getUriForFile(this, getPackageName() + ".plentyfiles", photo);
            i = new Intent(android.provider.MediaStore.ACTION_IMAGE_CAPTURE)
                .putExtra(android.provider.MediaStore.EXTRA_OUTPUT, out)
                .addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION | Intent.FLAG_GRANT_READ_URI_PERMISSION);
        } else if ("image".equals(kind)) {
            // Android's photo picker (images only, one): never the file picker, whose Recents shows the person's
            // own file names. Android 13 and newer, and 11 and 12 with the picker's update; older phones get the
            // gallery's own pick
            boolean picker = android.os.Build.VERSION.SDK_INT >= 33
                || (android.os.Build.VERSION.SDK_INT >= 30
                    && android.os.ext.SdkExtensions.getExtensionVersion(android.os.Build.VERSION_CODES.R) >= 2);
            if (picker) {
                i = new Intent(android.provider.MediaStore.ACTION_PICK_IMAGES).setType("image/*");
            } else {
                i = new Intent(Intent.ACTION_PICK, android.provider.MediaStore.Images.Media.EXTERNAL_CONTENT_URI);
            }
        } else if ("openmany".equals(kind)) {
            // one or several files at once (Plenty Warranty's Choose a file)
            i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType(mime != null ? mime : "*/*");
            i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        } else if ("folder".equals(kind)) {
            i = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        } else {
            i = new Intent("create".equals(kind) ? Intent.ACTION_CREATE_DOCUMENT : Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType(mime != null ? mime : "*/*");
            String name = in.getStringExtra("name");
            if (name != null) i.putExtra(Intent.EXTRA_TITLE, name);
        }
        try {
            startActivityForResult(i, 1);
        } catch (Throwable t) {
            answer(null);
        }
    }

    @Override
    protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        if ("code".equals(kind)) {
            answer(ScanIntentResult.parseActivityResult(result, data).getContents());
            return;
        }
        if ("barcode".equals(kind)) {
            // the format's name, a new line, then the text (plenty_shell::scan::Scanned::from_answer)
            ScanIntentResult r = ScanIntentResult.parseActivityResult(result, data);
            String text = r.getContents();
            String format = r.getFormatName();
            answer(text == null || format == null ? null : format + "\n" + text);
            return;
        }
        if ("unlock".equals(kind)) {
            answer(result == RESULT_OK ? "1" : "0");
            return;
        }
        if ("photo".equals(kind)) {
            // the file's path when the camera app took one; nothing when the person backed out
            java.io.File f = photo != null ? photo
                : new java.io.File(new java.io.File(getCacheDir(), "plenty"), "camera-" + request + ".jpg");
            answer(result == RESULT_OK && f.length() > 0 ? f.getAbsolutePath() : null);
            return;
        }
        if ("joinonce".equals(kind)) {
            // ok, already and the problem, a line each (plenty_sync::family::JoinOnce::from_answer)
            boolean already = data != null && data.getBooleanExtra("plenty_connect_already", false);
            String problem = data != null ? data.getStringExtra("plenty_connect_problem") : null;
            answer((result == RESULT_OK ? "1" : "0") + "\n" + (already ? "1" : "0") + "\n" + (problem == null ? "" : problem));
            return;
        }
        if ("sound".equals(kind) || "soundfile".equals(kind)) {
            Uri picked = null;
            if (result == RESULT_OK && data != null) {
                picked = "sound".equals(kind) ? pickedSound(data) : data.getData();
            }
            if (picked != null && "soundfile".equals(kind)) {
                try {
                    // still playable after the phone restarts
                    getContentResolver().takePersistableUriPermission(picked, Intent.FLAG_GRANT_READ_URI_PERMISSION);
                } catch (Throwable ignored) {
                    // playable until the phone restarts; the phone's alarm sound after that
                }
            }
            answer(picked == null ? null : picked + "\n" + soundTitle(picked));
            return;
        }
        if ("openmany".equals(kind)) {
            // each address on its own line; one file picked comes as data.getData(), several as the clip
            StringBuilder all = new StringBuilder();
            if (result == RESULT_OK && data != null) {
                android.content.ClipData clip = data.getClipData();
                if (clip != null) {
                    for (int n = 0; n < clip.getItemCount(); n++) {
                        Uri u = clip.getItemAt(n).getUri();
                        if (u != null) all.append(u.toString()).append('\n');
                    }
                } else if (data.getData() != null) {
                    all.append(data.getData().toString()).append('\n');
                }
            }
            answer(all.length() == 0 ? null : all.toString());
            return;
        }
        Uri uri = result == RESULT_OK && data != null ? data.getData() : null;
        if (uri != null && "folder".equals(kind)) {
            try {
                // keep the folder after the phone restarts
                getContentResolver().takePersistableUriPermission(uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
            } catch (Throwable ignored) {
                // still usable until the phone restarts
            }
        }
        answer(uri == null ? null : uri.toString());
    }

    @SuppressWarnings("deprecation")
    private static Uri pickedSound(Intent data) {
        if (android.os.Build.VERSION.SDK_INT >= 33) {
            return data.getParcelableExtra(android.media.RingtoneManager.EXTRA_RINGTONE_PICKED_URI, Uri.class);
        }
        return data.getParcelableExtra(android.media.RingtoneManager.EXTRA_RINGTONE_PICKED_URI);
    }

    /** A sound's title as Android names it; one line. */
    private String soundTitle(Uri u) {
        try {
            android.media.Ringtone r = android.media.RingtoneManager.getRingtone(this, u);
            String t = r == null ? null : r.getTitle(this);
            return t == null ? "" : t.replace('\n', ' ');
        } catch (Throwable t) {
            return "";
        }
    }

    private void answer(String uri) {
        try {
            picked(request, uri);
        } catch (Throwable t) {
            // never a crash; what went wrong (a class or method name, nothing personal) to the phone's log
            Log.w("PlentyPick", "the answer couldn't reach Rust", t);
        }
        finish();
    }
}
