# plenty-shell: every call to the phone's system, and why it can't be plain Rust

_Guide §12. The shell holds no logic and no words; it passes things through. Each entry here says what it reaches and why, and every `unsafe` block in `crates/plenty-shell` is listed with its review._

| Call | What it reaches | Why it isn't plain Rust |
|---|---|---|
| `android::KeystoreKey` | The Android Keystore, through JNI: make a P-256 signing key (`plenty-connect-<app>`, the same alias the Kotlin `ConnectKeys` uses), give its public half, sign, forget | The private key must never leave the Keystore (rule 5); only the Keystore can make and use it. Same alias, so a rewritten app keeps its key (rule 12) |

## Reviewed `unsafe`

| Where | What | Why it's safe |
|---|---|---|
| `android.rs`, `KeystoreKey::new` | `JavaVM::from_raw(app.vm_as_ptr())` | android-activity gives the process's `JavaVM` pointer, valid for the whole process; `from_raw` only wraps it (it checks for null), and every use attaches the calling thread first |
