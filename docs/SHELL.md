# plenty-shell: every call to the phone's system, and why it can't be plain Rust

_Guide §12. The shell holds no logic and no words; it passes things through. Each entry here says what it reaches and why, and every `unsafe` block in `crates/plenty-shell` is listed with its review._

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `phone::Phone` | The Java machine and the app's context (and its screen while open), which every call below goes through. Made from the open app, or by the shell for background work. Classes of the app's own (androidx, the shell's) load through its class loader, since a native thread only sees Android's | Every call needs a context |
| `background::schedule`, `PlentyWorker` | WorkManager: a job by name, once or every so often, on a network if asked. The shell's one Java class `PlentyWorker` (in `crates/plenty-shell/android`) is what WorkManager starts; it loads the app's library and calls `background` in Rust, which runs the app's `plenty_background_job(job, &Phone)`. R8 keep rules for the WorkManager classes Rust calls (and Room's database) are in `android/consumer-rules.pro` | Android only runs background work through a class it starts itself |
| `notify` | Channels, show (a tap opens the app; the icon is the app's `plenty_notification` drawable, else its icon), cancel, allowed; up to three buttons, each coming back through the shell's receiver `PlentyNotice` to the app's `plenty_notification_action`. Android's own `Notification.Builder`, which R8 never renames | Shown from a background job with the app closed |
| `permission` | `has`, and `ask` (Android's own question over the app; the app checks again after). The app's manifest must declare each one, or Android ignores the ask | |
| `files` | `pick` (a file to open, a file to make, a folder kept across restarts, a QR code through the camera with the Kotlin's scanner and options: zxing-android-embedded 4.3.0) through the shell's small activity `PlentyPick`, as NativeActivity can't receive an answer; `read`/`write` a picked file; `TreeFolder`, a picked folder as the folder sync's `Folder` (Android's own `DocumentsContract`); `share_text`, and `shared_file` + `share_file` (a file through the shell's `PlentyFiles`, androidx's FileProvider at the Kotlin's `<package>.plentyfiles` address and `cache/plenty` folder; files there go after a day, as the Kotlin's) | Android's pickers answer only an activity |
| `Phone::log` | A line in the phone's log, tagged `plenty`: ids and counts only (rule 7) | |
| `inbound` | Links handed in by other apps (the Kotlin `PlentyInbound`): `allowed` refuses `file://` into the app's own storage (as written, with `..` worked out, and with links followed) and `content://` to its own providers (one Android can't place is refused); `allowed_path` for a path in an extra. The path rules are plain Rust, tested on the computer | Placing a provider asks Android |
| `net::local_address` | This phone's Wi-Fi address (the Kotlin `PlentyLan.localAddress`: Wi-Fi first, then the hotspot; private IPv4 only), through Java's `NetworkInterface`; the choice is plain Rust (`net::pick`), tested on the computer | Listing network interfaces needs a system call; Java's is reviewed already |
| `zone::PhoneZone` | The phone's time zone (name, and offset at any moment, summer time included) from Java's `TimeZone`, for the calendar bridge's all-day days | Rust has no time-zone database; Android's is the person's |
| `crash` | The crash note (the Kotlin `PlentyCrashNote`): a panic hook writes what went wrong to `plenty_crash.txt` in the app's folder (the Kotlin's layout: the app, Android and the phone, when, the thread, the message and where); `take` hands it over once next time; `copy_details` puts it on the clipboard kept out of its preview. The rules are plain Rust, tested on the computer | Android's version, the phone's model and the clipboard are Android's |
| `family` | The family door at the Kotlin's address (`content://<package>.plentyconnect`), through the shell's provider `PlentyFamily`: Rust checks the caller (its package against its uid; the same key, or Restock's pinned certificate), then the app's `plenty_family_door` answers by `plenty_sync::family`'s rules, the Kotlin's word for word. `ask` and `others` for asking the other apps. Join once the older way (Plenty Connect 0.2's `JOIN_ONCE`) through the small activity `PlentyJoinOnce`, behind the signature-only `FAMILY` permission, which the shell declares with `SHARE_PAIR` as every Plenty app does (a sample signed with another key must remove both, or Android won't install it beside the real apps). The manifest lists the Plenty packages under `<queries>` (Android 11 hides other apps) | Android only lets apps ask each other through a class it starts itself Welcome back: `joined_here`. Pair once for the whole phone (the Kotlin `PairFamily`): the shell's provider `PlentyPair` at `<package>.plentypair` behind `SHARE_PAIR`, answering from the app's door (`Door::pairings`, `Door::unpair`); `pair_offers`, `pair_used_by`, `unpair_everywhere` | Android only lets apps ask each other through a class it starts itself |
| `android::KeystoreKey` | The Android Keystore, through JNI: make a P-256 signing key (`plenty-connect-<app>`, the same alias the Kotlin `ConnectKeys` uses), give its public half, sign, forget | The private key must never leave the Keystore (rule 5); only the Keystore can make and use it. Same alias, so a rewritten app keeps its key (rule 12) |

## Reviewed `unsafe`

| Where | What | Why it's safe |
|---|---|---|
| `android.rs`, `KeystoreKey::new` | `JavaVM::from_raw(app.vm_as_ptr())` | android-activity gives the process's `JavaVM` pointer, valid for the whole process; `from_raw` only wraps it (it checks for null), and every use attaches the calling thread first |

| `phone.rs`, `Phone::from_app` | `JavaVM::from_raw` and `JObject::from_raw(app.activity_as_ptr())` | The process's JavaVM, as above; the activity is android-activity's global reference, only read to take global references of our own (a `JObject` has no drop) |
| `files.rs`, `open` | `File::from_raw_fd(ParcelFileDescriptor.detachFd())` | `detachFd` hands the open descriptor over and nothing else keeps or closes it; the `File` owns it and closes it once |
| `files.rs`, `Java_org_plentysoftware_shell_PlentyPick_picked` | `#[no_mangle]` entry | The name JNI looks for; it only reads what JNI hands it |
| `family.rs`, `Java_org_plentysoftware_shell_PlentyFamily_answer` | `#[no_mangle]` entry, and calling the app's `plenty_family_door` | The name JNI looks for; it only reads what JNI hands it; the app's stub defines the door with exactly this signature |
| `family.rs`, `Java_org_plentysoftware_shell_PlentyJoinOnce_join` | `#[no_mangle]` entry, and calling the app's `plenty_family_door` | As above |
| `family.rs`, `Java_org_plentysoftware_shell_PlentyPair_answer` | `#[no_mangle]` entry, and calling the app's `plenty_family_door` | As above |
| `notify.rs`, `Java_org_plentysoftware_shell_PlentyNotice_action` | `#[no_mangle]` entry, and calling the app's `plenty_notification_action` | The name JNI looks for; it only reads what JNI hands it; the app's stub defines the handler with exactly this signature |
| `background.rs`, `Java_org_plentysoftware_shell_PlentyWorker_run` | `#[no_mangle]` entry, and calling the app's `plenty_background_job` | The name JNI looks for; it only reads what JNI hands it; the app's generated stub defines the job runner with exactly this signature |

## Still to build (outline, 13 December 2026)

What the rest of the shell needs, and how it reaches the system. Rust over JNI wherever Android allows it; a Java class only where Android insists on one (a class it starts itself, named in the manifest).

| Piece | How | Java class? |
|---|---|---|
| Widgets, Quick Settings tiles | Layouts plus a data bridge; Rust says what they show | Yes, per widget kind |

Packaging: the Java classes go in one Android library (`crates/plenty-shell/android`), built once and shared; an app's repo holds only its manifest and its stub, `plenty_shell::app_hooks!` (its background jobs, family door and notification buttons, under the names the shell calls; `plenty_shell::defaults` for what it doesn't need). An app crate sets `unsafe_code = "deny"`, not "forbid", so the stub's three exports can be allowed. Testing: each piece in the sample app on the Pixel 9a, then the Standard's accessibility checks. Anything that needs a permission granted on the phone waits for Declan's click-test.
