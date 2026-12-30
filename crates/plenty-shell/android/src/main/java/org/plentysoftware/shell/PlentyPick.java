package org.plentysoftware.shell;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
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
        if (scanning()) {
            // the camera is checked here, before the scanner opens, so its own "Barcode Scanner: Sorry, the Android
            // camera encountered a problem" never shows (the phone click-through, 18 Dec 2026): no camera, or the
            // camera refused, is answered straight back, and the app's page says so with Paste still there
            if (!getPackageManager().hasSystemFeature(android.content.pm.PackageManager.FEATURE_CAMERA_ANY)) {
                answer("qr".equals(kind) ? "nocamera" : null);
                return;
            }
            if (checkSelfPermission(android.Manifest.permission.CAMERA) != android.content.pm.PackageManager.PERMISSION_GRANTED) {
                // Android's own question; the answer comes to onRequestPermissionsResult
                requestPermissions(new String[] {android.Manifest.permission.CAMERA}, 2);
                return;
            }
            i = scanIntent();
        } else if ("handover".equals(kind)) {
            // the ringing ring's sound handed to another Plenty app (Plenty Music's wake-up music), over the lock
            // screen; its answer goes to the ringing service, not to Rust
            if (android.os.Build.VERSION.SDK_INT >= 27) {
                setShowWhenLocked(true);
                setTurnScreenOn(true);
            }
            if (!PlentyRing.claimHandOver(in.getStringExtra("ring"))) {
                finish();
                return;
            }
            i = new Intent(in.getStringExtra("action")).setPackage(in.getStringExtra("package"))
                .putExtra("play", in.getStringExtra("play"))
                .putExtra("fade_seconds", in.getIntExtra("fade", 30));
        } else if ("family".equals(kind)) {
            // another Plenty app's screen that answers (Plenty Music's "wake up to" picker for Plenty Clock): its
            // package, action and string extras; the answer is its extras as JSON (plenty_shell::files::family_answer)
            i = new Intent(in.getStringExtra("action")).setPackage(in.getStringExtra("package"));
            String[] keys = in.getStringArrayExtra("keys");
            String[] values = in.getStringArrayExtra("values");
            if (keys != null && values != null) {
                for (int n = 0; n < Math.min(keys.length, values.length); n++) i.putExtra(keys[n], values[n]);
            }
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
        } else if ("images".equals(kind)) {
            // several photos at once through Android's photo picker (Plenty Notes' pictures, Plenty Plants' Your
            // photos), up to "most" and never more than the picker allows; older phones get the gallery's own pick,
            // asked for several (a gallery that can't gives one)
            boolean picker = android.os.Build.VERSION.SDK_INT >= 33
                || (android.os.Build.VERSION.SDK_INT >= 30
                    && android.os.ext.SdkExtensions.getExtensionVersion(android.os.Build.VERSION_CODES.R) >= 2);
            if (picker) {
                int most = Math.max(2, Math.min(in.getIntExtra("most", 20),
                    android.provider.MediaStore.getPickImagesMaxLimit()));
                i = new Intent(android.provider.MediaStore.ACTION_PICK_IMAGES).setType("image/*")
                    .putExtra(android.provider.MediaStore.EXTRA_PICK_IMAGES_MAX, most);
            } else {
                i = new Intent(Intent.ACTION_PICK, android.provider.MediaStore.Images.Media.EXTERNAL_CONTENT_URI)
                    .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            }
        } else if ("openmany".equals(kind)) {
            // one or several files at once (Plenty Warranty's Choose a file)
            i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType(mime != null ? mime : "*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        } else if ("permission".equals(kind)) {
            // one permission (Plenty Core 0.34.0, plan 3.1): Android's own question for the ones the app declares,
            // then "after" (location all the time: Android 11 and newer open the app's location page for it)
            askNow(in.getStringArrayExtra("permissions"), 3);
            return;
        } else if ("page".equals(kind)) {
            // the closest page Android has for one switch, watched until it's on (PlentyPermissionWatch)
            openPage();
            return;
        } else if ("role".equals(kind)) {
            // a default app role (phone, texting) through Android's own question
            i = null;
            String role = in.getStringExtra("role");
            if (Build.VERSION.SDK_INT >= 29) {
                android.app.role.RoleManager rm = getSystemService(android.app.role.RoleManager.class);
                if (rm != null && role != null && rm.isRoleAvailable(role)) i = rm.createRequestRoleIntent(role);
            } else if ("android.app.role.SMS".equals(role)) {
                i = new Intent(android.provider.Telephony.Sms.Intents.ACTION_CHANGE_DEFAULT)
                    .putExtra(android.provider.Telephony.Sms.Intents.EXTRA_PACKAGE_NAME, getPackageName());
            } else if ("android.app.role.DIALER".equals(role)) {
                i = new Intent(android.telecom.TelecomManager.ACTION_CHANGE_DEFAULT_DIALER)
                    .putExtra(android.telecom.TelecomManager.EXTRA_CHANGE_DEFAULT_DIALER_PACKAGE_NAME, getPackageName());
            }
            if (i == null) {
                answer("0");
                return;
            }
        } else if ("media".equals(kind)) {
            // Android's own request to move photos and videos to its bin, bring them back, or delete them (Android 11
            // and newer; the person says yes once for them all, or not at all when Manage media is allowed)
            mediaRequest();
            return;
        } else if ("folder".equals(kind)) {
            i = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        } else {
            // its own variable: Lint followed `i` from the branches above that give it a file's address, and read
            // setType here as clearing one (IntentReset); this intent never has an address
            Intent doc = new Intent("create".equals(kind) ? Intent.ACTION_CREATE_DOCUMENT : Intent.ACTION_OPEN_DOCUMENT);
            doc.addCategory(Intent.CATEGORY_OPENABLE);
            doc.setType(mime != null ? mime : "*/*");
            String name = in.getStringExtra("name");
            if (name != null) doc.putExtra(Intent.EXTRA_TITLE, name);
            i = doc;
        }
        try {
            startActivityForResult(i, 1);
        } catch (Throwable t) {
            if ("handover".equals(kind)) {
                // the other app isn't here: the ring's own sound now
                PlentyRing.handedOver(false);
                finish();
                return;
            }
            answer(null);
        }
    }

    /** Whether this pick is the camera's scanner (a QR code, any barcode, or Join Plenty Connect's QR code). */
    private boolean scanning() {
        return "code".equals(kind) || "barcode".equals(kind) || "qr".equals(kind);
    }

    /** The scanner, as the Kotlin apps scan: the app's prompt over the camera, no beep, any way up. */
    private Intent scanIntent() {
        ScanOptions o = new ScanOptions().setPrompt(getIntent().getStringExtra("prompt")).setBeepEnabled(false)
            .setOrientationLocked(false);
        // QR codes only, except "barcode" (Plenty Wallet): every format the scanner reads, as Wallet 0.20.4 scanned
        if (!"barcode".equals(kind)) o.setDesiredBarcodeFormats(ScanOptions.QR_CODE);
        return o.createScanIntent(this);
    }

    // ------------------------------------------------------------------ one permission (plan 3.1)

    /** The answer was given (each pick answers once). */
    private boolean answered;
    /** The page or question took the screen, so the next onResume is the person coming back. */
    private boolean away;

    private boolean byPermission() {
        return "permission".equals(kind) || "page".equals(kind) || "role".equals(kind) || "media".equals(kind);
    }

    /** Asks Android's question for the declared ones of {@code wanted} (an answer of "0" when none is declared). */
    private void askNow(String[] wanted, int code) {
        java.util.List<String> ask = new java.util.ArrayList<>();
        if (wanted != null) {
            for (String p : wanted) if (p != null && PlentyPermissionWatch.declared(this, p)) ask.add(p);
        }
        if (ask.isEmpty()) {
            answer(PlentyPermissionWatch.granted(this, getIntent().getStringExtra("key")) ? "1" : "0");
            return;
        }
        String[] list = ask.toArray(new String[0]);
        PlentyPermissionWatch.markAsked(this, list);
        if (code == 4) {
            // location all the time on Android 11 and newer is a page, not a question: watched, so the app comes
            // back by itself once it's allowed
            PlentyPermissionWatch.watch(this, "all:" + String.join(",", list), getIntent().getStringExtra("back"),
                getIntent().getStringExtra("channel"), () -> answer("1"));
        }
        requestPermissions(list, code);
    }

    private void openPage() {
        Intent in = getIntent();
        String key = in.getStringExtra("key");
        if (PlentyPermissionWatch.granted(this, key)) {
            answer("1");
            return;
        }
        String[] actions = { in.getStringExtra("action"), in.getStringExtra("fallback"),
            android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS };
        int[] data = { in.getIntExtra("data", 0), in.getIntExtra("fallback_data", 0), 1 };
        for (int n = 0; n < actions.length; n++) {
            if (actions[n] == null || actions[n].isEmpty()) continue;
            Intent page = new Intent(actions[n]);
            if (data[n] == 1) page.setData(Uri.parse("package:" + getPackageName()));
            if (data[n] == 2) page.putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, getPackageName());
            try {
                startActivityForResult(page, 5);
            } catch (Throwable notHere) {
                continue;
            }
            PlentyPermissionWatch.watch(this, key, in.getStringExtra("back"), in.getStringExtra("channel"), () -> {
                // the page this pick opened closes itself, where Android lets it (it's in the app's own task)
                try {
                    finishActivity(5);
                } catch (Throwable ignored) {
                    // the page is in its own task: the app is brought forward instead
                }
                answer("1");
            });
            return;
        }
        answer("0");
    }

    private void mediaRequest() {
        if (Build.VERSION.SDK_INT < 30) {
            answer("-1");
            return;
        }
        String[] uris = getIntent().getStringArrayExtra("uris");
        java.util.List<Uri> list = new java.util.ArrayList<>();
        if (uris != null) for (String u : uris) if (u != null && !u.isEmpty()) list.add(Uri.parse(u));
        if (list.isEmpty()) {
            answer("1");
            return;
        }
        try {
            String how = getIntent().getStringExtra("how");
            android.app.PendingIntent pi = "delete".equals(how)
                ? android.provider.MediaStore.createDeleteRequest(getContentResolver(), list)
                : android.provider.MediaStore.createTrashRequest(getContentResolver(), list, !"restore".equals(how));
            startIntentSenderForResult(pi.getIntentSender(), 6, null, 0, 0, 0);
        } catch (Throwable t) {
            Log.w("PlentyPick", "Android's media request couldn't open: " + t.getClass().getSimpleName());
            answer("0");
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        if ("page".equals(kind)) away = true;
    }

    @Override
    protected void onStop() {
        super.onStop();
        if ("page".equals(kind)) away = true;
    }

    @Override
    protected void onResume() {
        super.onResume();
        // back from the page: by Back, or by the app coming forward
        if ("page".equals(kind) && away && !answered) {
            PlentyPermissionWatch.stop();
            answer(PlentyPermissionWatch.granted(this, getIntent().getStringExtra("key")) ? "1" : "0");
        }
    }

    @Override
    protected void onDestroy() {
        // closed from outside (the app's screen came forward over it): the answer is what the phone says now; never
        // when the screen only turned
        if (byPermission() && !answered && isFinishing()) {
            String key = getIntent().getStringExtra("key");
            if (!"media".equals(kind)) PlentyPermissionWatch.stop();
            boolean yes = !"media".equals(kind) && PlentyPermissionWatch.granted(this, key);
            try {
                picked(request, yes ? "1" : "0");
            } catch (Throwable t) {
                Log.w("PlentyPick", "the answer couldn't reach Rust", t);
            }
            answered = true;
        }
        super.onDestroy();
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(code, permissions, results);
        if ((code == 3 || code == 4) && "permission".equals(kind)) {
            if (answered) return;
            Intent in = getIntent();
            String[] after = in.getStringArrayExtra("after");
            String first = in.getStringExtra("first_key");
            if (code == 3 && after != null && after.length > 0 && PlentyPermissionWatch.granted(this, first)) {
                if (PlentyPermissionWatch.granted(this, in.getStringExtra("key"))) {
                    answer("1");
                    return;
                }
                askNow(after, 4);
                return;
            }
            PlentyPermissionWatch.stop();
            answer(PlentyPermissionWatch.granted(this, in.getStringExtra("key")) ? "1" : "0");
            return;
        }
        if (code != 2 || !scanning()) return;
        boolean allowed = results != null && results.length > 0
            && results[0] == android.content.pm.PackageManager.PERMISSION_GRANTED;
        if (!allowed) {
            // refused (or Android didn't ask, after "Don't allow" twice): said plainly by the app, never as a
            // camera problem
            answer("qr".equals(kind) ? "refused" : null);
            return;
        }
        try {
            startActivityForResult(scanIntent(), 1);
        } catch (Throwable t) {
            answer("qr".equals(kind) ? "nocamera" : null);
        }
    }

    @Override
    protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        if ("page".equals(kind)) return; // answered when the person is back (onResume) or the switch is on
        if ("role".equals(kind)) {
            answer(PlentyPermissionWatch.granted(this, getIntent().getStringExtra("key")) ? "1" : "0");
            return;
        }
        if ("media".equals(kind)) {
            answer(result == RESULT_OK ? "1" : "0");
            return;
        }
        if ("handover".equals(kind)) {
            PlentyRing.handedOver(result == RESULT_OK);
            finish();
            return;
        }
        if ("family".equals(kind)) {
            // every extra the other app answered, as text, in one JSON object; nothing when it said no
            if (result != RESULT_OK) {
                answer(null);
                return;
            }
            org.json.JSONObject o = new org.json.JSONObject();
            Bundle b = data == null ? null : data.getExtras();
            if (b != null) {
                for (String k : b.keySet()) {
                    Object v = b.get(k);
                    if (v instanceof String || v instanceof Number || v instanceof Boolean) {
                        try {
                            o.put(k, String.valueOf(v));
                        } catch (Exception ignored) {
                            // a key Android can't hold: left out
                        }
                    }
                }
            }
            answer(o.toString());
            return;
        }
        if ("qr".equals(kind)) {
            // read, a new line, then the code's text; cancel when the person backed out
            // (plenty_shell::scan::Qr::from_answer)
            String text = ScanIntentResult.parseActivityResult(result, data).getContents();
            answer(text == null || text.isEmpty() ? "cancel" : "read\n" + text);
            return;
        }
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
        if ("openmany".equals(kind) || "images".equals(kind)) {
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

    /** An answer that came another way (the Quick Settings tile's question, PlentyTile.requestAdd) to the Rust that
     *  waits for it, as a pick's. */
    static void deliver(int request, String answer) {
        try {
            picked(request, answer);
        } catch (Throwable t) {
            Log.w("PlentyPick", "the answer couldn't reach Rust", t);
        }
    }

    private void answer(String uri) {
        if (byPermission()) {
            if (answered) return;
            answered = true;
        }
        try {
            picked(request, uri);
        } catch (Throwable t) {
            // never a crash; what went wrong (a class or method name, nothing personal) to the phone's log
            Log.w("PlentyPick", "the answer couldn't reach Rust", t);
        }
        finish();
    }
}
