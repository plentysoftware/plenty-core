# plenty-shell: every call to the phone's system, and why it can't be plain Rust

_Guide §12. The shell holds no logic and no words; it passes things through. Each entry here says what it reaches and why, and every `unsafe` block in `crates/plenty-shell` is listed with its review._

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `background::schedule`, `PlentyWorker` | WorkManager: a job by name, once or every so often, on a network if asked. The shell's one Java class `PlentyWorker` (in `crates/plenty-shell/android`) is what WorkManager starts; it loads the app's library and calls `background` in Rust, which runs the app's `plenty_background_job` | Android only runs background work through a class it starts itself |
| `android::KeystoreKey` | The Android Keystore, through JNI: make a P-256 signing key (`plenty-connect-<app>`, the same alias the Kotlin `ConnectKeys` uses), give its public half, sign, forget | The private key must never leave the Keystore (rule 5); only the Keystore can make and use it. Same alias, so a rewritten app keeps its key (rule 12) |

## Reviewed `unsafe`

| Where | What | Why it's safe |
|---|---|---|
| `android.rs`, `KeystoreKey::new` | `JavaVM::from_raw(app.vm_as_ptr())` | android-activity gives the process's `JavaVM` pointer, valid for the whole process; `from_raw` only wraps it (it checks for null), and every use attaches the calling thread first |

| `background.rs`, `schedule` | `JavaVM::from_raw` and `JObject::from_raw(app.activity_as_ptr())` | The process's JavaVM, as above; the activity is android-activity's global reference, only read, and never deleted here (a `JObject` has no drop) |
| `background.rs`, `Java_org_plentysoftware_shell_PlentyWorker_run` | `#[no_mangle]` entry, and calling the app's `plenty_background_job` | The name JNI looks for; it only reads what JNI hands it; the app's generated stub defines the job runner with exactly this signature |

## Still to build (outline, 13 December 2026)

What the rest of the shell needs, and how it reaches the system. Rust over JNI wherever Android allows it; a Java class only where Android insists on one (a class it starts itself, named in the manifest).

| Piece | How | Java class? |
|---|---|---|
| `Notify`: channels, show, cancel, the one or two actions | `NotificationManager` and `NotificationCompat` calls over JNI; actions come back through a `BroadcastReceiver` | Yes: one small receiver that hands the action's id to Rust |
| `Permissions`: ask, with the app's plain reason | `requestPermissions` on the activity over JNI; the answer comes back through the activity | No (NativeActivity's callbacks), to be checked |
| `Pick`, `ShareOut`: files, folders, the share sheet | Intents over JNI; results through the activity | No, to be checked |
| `ScanCode`: the camera for QR codes | CameraX is Java-only: a small activity that returns the text | Yes |
| The family door | The same signature-protected `ContentProvider` as the Kotlin `ConnectFamily` (`status`, `code`, `join`, `leave`, `sync`, `resync`), answering from Rust, so Kotlin and Rust apps join each other | Yes: the provider class, answering through JNI |
| Widgets, Quick Settings tiles | Layouts plus a data bridge; Rust says what they show | Yes, per widget kind |

Packaging: the Java classes go in one Android library (`crates/plenty-shell/android`), built once and shared; an app's repo holds only its manifest and a generated stub. Testing: each piece in the sample app on the Pixel 9a, then the Standard's accessibility checks. Anything that needs a permission granted on the phone waits for Declan's click-test.
