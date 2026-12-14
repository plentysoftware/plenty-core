//! Syncing with your other phones on the same Wi-Fi, and through a shared folder, without a server (the Kotlin
//! `org.plentysoftware.sync`, sync-engine.md). The crypto is `plenty-crypto`'s `pairing` and `folder`; finding the
//! other phone on the Wi-Fi and the folder's place are the shell's. [runner] runs it all for any app.

pub mod core;
pub mod folder;
pub mod keep;
pub mod ledger;
pub mod runner;
pub mod wire;
