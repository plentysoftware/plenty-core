# plenty-shell: every call to the phone's system, and why it can't be plain Rust

_Guide §12. The shell holds no logic and no words; it passes things through. Each entry here says what it reaches and why, and every `unsafe` block in `crates/plenty-shell` is listed with its review._

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `phone::Phone` | The Java machine and the app's context (and its screen while open), which every call below goes through. Made from the open app, or by the shell for background work. Classes of the app's own (androidx, the shell's) load through its class loader, since a native thread only sees Android's | Every call needs a context |
| `background::schedule`, `PlentyWorker` | WorkManager: a job by name, once or every so often, on a network if asked. The shell's one Java class `PlentyWorker` (in `crates/plenty-shell/android`) is what WorkManager starts; it loads the app's library and calls `background` in Rust, which runs the app's `plenty_background_job(job, &Phone)`. R8 keep rules for the WorkManager classes Rust calls (and Room's database) are in `android/consumer-rules.pro` | Android only runs background work through a class it starts itself |
| `notify` | Channels, show (a tap opens the app; the icon is the app's `plenty_notification` drawable, else its icon), cancel, allowed. Android's own `Notification.Builder`, which R8 never renames | Shown from a background job with the app closed |
| `permission` | `has`, and `ask` (Android's own question over the app; the app checks again after). The app's manifest must declare each one, or Android ignores the ask | |
| `files` | `pick` (a file to open, a file to make, a folder kept across restarts) through the shell's small activity `PlentyPick`, as NativeActivity can't receive an answer; `read`/`write` a picked file; `TreeFolder`, a picked folder as the folder sync's `Folder` (Android's own `DocumentsContract`); `share_text` (the share sheet) | Android's pickers answer only an activity |
| `Phone::log` | A line in the phone's log, tagged `plenty`: ids and counts only (rule 7) | |
| `android::KeystoreKey` | The Android Keystore, through JNI: make a P-256 signing key (`plenty-connect-<app>`, the same alias the Kotlin `ConnectKeys` uses), give its public half, sign, forget | The private key must never leave the Keystore (rule 5); only the Keystore can make and use it. Same alias, so a rewritten app keeps its key (rule 12) |

## Reviewed `unsafe`

| Where | What | Why it's safe |
|---|---|---|
| `android.rs`, `KeystoreKey::new` | `JavaVM::from_raw(app.vm_as_ptr())` | android-activity gives the process's `JavaVM` pointer, valid for the whole process; `from_raw` only wraps it (it checks for null), and every use attaches the calling thread first |

| `phone.rs`, `Phone::from_app` | `JavaVM::from_raw` and `JObject::from_raw(app.activity_as_ptr())` | The process's JavaVM, as above; the activity is android-activity's global reference, only read to take global references of our own (a `JObject` has no drop) |
| `files.rs`, `open` | `File::from_raw_fd(ParcelFileDescriptor.detachFd())` | `detachFd` hands the open descriptor over and nothing else keeps or closes it; the `File` owns it and closes it once |
| `files.rs`, `Java_org_plentysoftware_shell_PlentyPick_picked` | `#[no_mangle]` entry | The name JNI looks for; it only reads what JNI hands it |
| `background.rs`, `Java_org_plentysoftware_shell_PlentyWorker_run` | `#[no_mangle]` entry, and calling the app's `plenty_background_job` | The name JNI looks for; it only reads what JNI hands it; the app's generated stub defines the job runner with exactly this signature |

## Still to build (outline, 13 December 2026)

What the rest of the shell needs, and how it reaches the system. Rust over JNI wherever Android allows it; a Java class only where Android insists on one (a class it starts itself, named in the manifest).

| Piece | How | Java class? |
|---|---|---|
| Notification actions (a button on a notification) | Through a `BroadcastReceiver` that hands the action's id to Rust | Yes: one small receiver |
| Sharing a file (not just words) | Needs a `FileProvider` in the shell's manifest, then the share sheet as `files::share_text` does | No, a manifest entry |
| `ScanCode`: the camera for QR codes | CameraX is Java-only: a small activity that returns the text | Yes |
| The family door | The same signature-protected `ContentProvider` as the Kotlin `ConnectFamily` (`status`, `code`, `join`, `leave`, `sync`, `resync`), answering from Rust, so Kotlin and Rust apps join each other | Yes: the provider class, answering through JNI |
| Widgets, Quick Settings tiles | Layouts plus a data bridge; Rust says what they show | Yes, per widget kind |

Packaging: the Java classes go in one Android library (`crates/plenty-shell/android`), built once and shared; an app's repo holds only its manifest and a generated stub. Testing: each piece in the sample app on the Pixel 9a, then the Standard's accessibility checks. Anything that needs a permission granted on the phone waits for Declan's click-test.
