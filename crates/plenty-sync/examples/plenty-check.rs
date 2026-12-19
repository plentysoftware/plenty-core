//! The command-line test program (plan, Phase 2): joins a Plenty Connect server as a test "app", syncs a collection
//! both ways, and restores. For checking Plenty Core against a real server from a computer.
//!
//!   cargo run -p plenty-sync --example plenty-check -- join '<the QR code's plentyconnect:// link>' <folder>
//!   cargo run -p plenty-sync --example plenty-check -- hello <folder>
//!   cargo run -p plenty-sync --example plenty-check -- add <folder> <collection> '<JSON>'
//!   cargo run -p plenty-sync --example plenty-check -- sync <folder> <collection>
//!   cargo run -p plenty-sync --example plenty-check -- list <folder> <collection>
//!   cargo run -p plenty-sync --example plenty-check -- restore <folder> <collection>
//!   cargo run -p plenty-sync --example plenty-check -- delete <folder> <collection> <id>
//!   cargo run -p plenty-sync --example plenty-check -- leave <folder>
//!   cargo run -p plenty-sync --example plenty-check -- leave-server <folder>   (the test person leaves the server; their data goes)
//!
//! The folder holds this test app's store and its key. The key is in a file there because this is a computer, not a
//! phone: a phone's key never leaves its Keystore. Prints counts and ids only.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use plenty_crypto::signing::DeviceKey;
use plenty_crypto::CryptoError;
use plenty_store::{Store, StoreRestore};
use plenty_sync::http::UreqHttp;
use plenty_sync::link::JoinLink;
use plenty_sync::{AppInfo, Client, Engine, SystemClock};

struct FileKey(p256::SecretKey, std::path::PathBuf);

impl DeviceKey for FileKey {
    fn public_spki(&self) -> Vec<u8> {
        plenty_crypto::keys::spki(&self.0.public_key())
    }
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let sig: Signature = SigningKey::from(&self.0).sign(message);
        Ok(sig.to_der().as_bytes().to_vec())
    }
    fn forget(&self) {
        let _ = std::fs::remove_file(&self.1);
    }
}

fn open(dir: &Path) -> (Client, Arc<Store>) {
    std::fs::create_dir_all(dir).expect("the folder can't be made");
    let key_path = dir.join("test-key.der");
    let key = match std::fs::read(&key_path)
        .ok()
        .and_then(|b| p256::SecretKey::from_pkcs8_der(&b).ok())
    {
        Some(k) => k,
        None => {
            let k = plenty_crypto::keys::new_secret();
            std::fs::write(&key_path, k.to_pkcs8_der().expect("key").as_bytes())
                .expect("the key can't be saved");
            k
        }
    };
    let install_path = dir.join("install-id");
    let install = std::fs::read_to_string(&install_path).unwrap_or_else(|_| {
        let id: String = plenty_crypto::keys::random_bytes(8)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let _ = std::fs::write(&install_path, &id);
        id
    });
    let store = Arc::new(Store::open(dir).expect("the store can't be opened"));
    let info = AppInfo {
        app: "check".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        group: None,
        install: format!("check_{install}"),
    };
    let client = Client::new(
        info,
        Arc::new(UreqHttp::new()),
        Arc::new(FileKey(key, key_path)),
        store.clone(),
        Arc::new(SystemClock),
    );
    (client, store)
}

fn fail(e: impl std::fmt::Display) -> ! {
    eprintln!("{e}");
    std::process::exit(1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| {
        args.get(i)
            .cloned()
            .unwrap_or_else(|| fail("Not enough words. See the top of plenty-check.rs."))
    };
    match arg(0).as_str() {
        "join" => {
            let link = JoinLink::parse(&arg(1))
                .unwrap_or_else(|| fail("That isn't a Plenty Connect join link."));
            let (c, _) = open(Path::new(&arg(2)));
            c.join(&link, "Plenty Core check", Some("Plenty Core check"))
                .unwrap_or_else(|e| fail(e));
            println!(
                "joined: device {}, encrypted {}, key checked {}",
                c.device_id().unwrap_or_default(),
                c.is_encrypted(),
                c.is_key_checked()
            );
        }
        "hello" => {
            let (c, _) = open(Path::new(&arg(1)));
            let h = c.hello().unwrap_or_else(|e| fail(e));
            let features = h
                .get("features")
                .and_then(|f| f.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            println!(
                "hello: {} people, {features} features, signs v2 {}, restore sources {}",
                c.people().len(),
                c.signs_v2(),
                c.restore_sources().len()
            );
        }
        "add" => {
            let (c, s) = open(Path::new(&arg(1)));
            let data: serde_json::Value =
                serde_json::from_str(&arg(3)).unwrap_or_else(|_| fail("That isn't JSON."));
            let n = s.list(&arg(2)).map(|l| l.len()).unwrap_or(0);
            let id = format!(
                "{}check{}",
                c.prefix().unwrap_or_else(|| fail("Join first.")),
                n + 1
            );
            s.put(&arg(2), &id, data, 0).unwrap_or_else(|e| fail(e));
            println!("added {id}");
        }
        "sync" => {
            let (c, s) = open(Path::new(&arg(1)));
            // a placeholder kept on this computer, so the collection is synced even when nothing's in it yet
            if s.get(&arg(2), "_check_placeholder")
                .ok()
                .flatten()
                .is_none()
            {
                s.put(&arg(2), "_check_placeholder", serde_json::json!({}), 0)
                    .unwrap_or_else(|e| fail(e));
                s.set_here_only(&arg(2), "_check_placeholder", true)
                    .unwrap_or_else(|e| fail(e));
            }
            let r = Engine::new(&c, s.as_ref())
                .sync()
                .unwrap_or_else(|e| fail(e));
            println!(
                "sent {}, deleted {}, received {}, failed {}",
                r.sent, r.deleted, r.received, r.failed
            );
            for p in r.problems {
                println!("  {} {}: {}", p.collection, p.id, p.words());
            }
        }
        "list" => {
            let (_, s) = open(Path::new(&arg(1)));
            let all = s.list(&arg(2)).unwrap_or_else(|e| fail(e));
            println!(
                "{} records in {}",
                all.iter().filter(|r| !r.here_only).count(),
                arg(2)
            );
        }
        "restore" => {
            let (c, s) = open(Path::new(&arg(1)));
            let app = StoreRestore {
                store: s.as_ref(),
                prefix: c.prefix().unwrap_or_else(|| fail("Join first.")),
                collections: vec![arg(2)],
            };
            let r = c.restore(&app).unwrap_or_else(|e| fail(e));
            println!("restored {}, failed {}", r.restored, r.failed);
        }
        "delete" => {
            // deleted here, so the next sync deletes it on the server too (as an app's delete does)
            let (_, s) = open(Path::new(&arg(1)));
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            s.delete(&arg(2), &arg(3), now).unwrap_or_else(|e| fail(e));
            println!("deleted {}", arg(3));
        }
        "leave-server" => {
            // the test person leaves the server altogether, every device of theirs, and asks for their data to go
            let (c, _) = open(Path::new(&arg(1)));
            let left = c.leave_server(true).unwrap_or_else(|e| fail(e));
            println!(
                "left the server{}; the person and their data go {}",
                if left.told {
                    ""
                } else {
                    " (on this computer only: the server couldn't be told)"
                },
                left.delete_at
                    .map(|t| format!("at {t} (ms)"))
                    .unwrap_or_else(|| "now".into())
            );
        }
        "leave" => {
            let (c, _) = open(Path::new(&arg(1)));
            c.leave(false).unwrap_or_else(|e| fail(e));
            println!("left");
        }
        _ => fail("Not a command. See the top of plenty-check.rs."),
    }
}
