//! Other ways to sync, run for any app (the Kotlin `PlentySync`, `PhoneSync`, `FolderSync` and `PlentyPairActivity`'s
//! work): one sync reads the app's things, syncs with every paired phone found on the Wi-Fi and with the folder, and
//! notes what happened; pairing shows or scans a code and keeps the pair once both people say the six digits match.
//!
//! What it needs from the phone is behind small traits: [Sealer](super::keep::Sealer) (the Keystore),
//! [Nearby] (the phone's Wi-Fi address and Android's network service discovery) and the folder
//! ([Folder](super::folder::Folder), the shell's `TreeFolder`). Scheduling stays the app's (the shell's background
//! work): [delay_to_slot] says when, so paired phones run their rounds at the same times and meet.
//!
//! An app gives an [App]: its key (`clock`), this phone's name, its collections and its [Store] (whose `include`
//! honours the app's send kinds: a kind turned off is neither sent nor deleted on the other phone).

use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use plenty_crypto::folder::Lock as FileLock;
use plenty_crypto::keys::{new_secret, random_bytes, spki, Key};
use plenty_crypto::pairing;

use super::core::{Core, Store};
use super::folder::{round as folder_round, Folder, Locking, Memory, ROUNDS};
use super::keep::{Keep, Lock, Paired};
use super::ledger::{Item, REFS};
use super::wire::{
    initiate, pair_answer, pair_ask, respond, Files, Link, PairOffer, Side, Want, WireError, SECRET,
};

/// How long a round looks and listens for the other phone: in the background, soon after a change, and Sync now.
pub const BACKGROUND_MS: i64 = 45_000;
/// Soon after a change.
pub const QUICK_MS: i64 = 10_000;
/// Sync now.
pub const NOW_MS: i64 = 120_000;
/// How long a pairing code works.
pub const CODE_MS: i64 = 5 * 60 * 1000;
const READ_TIMEOUT: Duration = Duration::from_secs(20);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_STRANGERS: usize = 20;
const LOOK_MS: i64 = 6_000;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// How long files may carry on after a round stops looking (the rest goes next time).
pub fn files_ms(listen_ms: i64) -> i64 {
    if listen_ms >= NOW_MS {
        20 * 60_000
    } else if listen_ms >= BACKGROUND_MS {
        6 * 60_000
    } else {
        2 * 60_000
    }
}

/// Java's `String.hashCode`, which the Kotlin's port is made from.
fn java_hash(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}

/// The port an app listens on: the same on both phones (and as the Kotlin), so the last address is enough.
pub fn port(app: &str) -> u16 {
    let h = java_hash(app) & 0x7fff_ffff;
    u16::try_from(41_000 + h % 2_000).unwrap_or(41_000)
}

/// How long until the next whole interval on the clock (every 15 minutes: :00, :15, :30, :45), at least 30 s away,
/// so phones with the same interval run their rounds together (the Kotlin `delayToSlot`). ms.
pub fn delay_to_slot(now: i64, minutes: i64) -> i64 {
    let ms = minutes.max(15) * 60_000;
    let mut next = (now.div_euclid(ms) + 1) * ms;
    if next - now < 30_000 {
        next += ms;
    }
    next - now
}

/// Only phones on this Wi-Fi: private and link-local addresses, never this phone's loopback.
pub fn nearby(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !v4.is_loopback() && (v4.is_private() || v4.is_link_local()),
        IpAddr::V6(v6) => {
            let s = v6.segments().first().copied().unwrap_or(0);
            !v6.is_loopback() && ((s & 0xffc0) == 0xfe80 || (s & 0xffc0) == 0xfec0)
        }
    }
}

/// The phone's Wi-Fi and Android's network service discovery (the shell's).
pub trait Nearby: Send + Sync {
    /// This phone's address on the Wi-Fi, or `None` (not on Wi-Fi).
    fn local_address(&self) -> Option<Ipv4Addr>;
    /// Listens under `names` (`_plentysync._tcp.`) on `port` until the handle is dropped.
    fn advertise(&self, names: &[String], port: u16) -> Box<dyn Send>;
    /// Looks for `names` for up to `wait_ms`: (name, where).
    fn look(&self, names: &[String], wait_ms: i64) -> Vec<(String, SocketAddr)>;
    /// Whether a phone at `ip` may talk to this one (on this Wi-Fi; tests allow this computer).
    fn allows(&self, ip: IpAddr) -> bool {
        nearby(ip)
    }
}

/// The service type paired phones listen under.
pub const SERVICE: &str = "_plentysync._tcp.";

/// An app's side of Other ways to sync.
pub struct App<'a> {
    /// The app's key (`clock`, `notes`): the same as its Plenty Connect app.
    pub app: &'a str,
    /// This phone's name, as the other phone shows it.
    pub name: &'a str,
    /// The collections synced, parents first.
    pub collections: Vec<String>,
    /// The app's records.
    pub store: &'a dyn Store,
    /// The app offers sync with another phone.
    pub phone: bool,
    /// The app offers sync through a folder.
    pub folder: bool,
    /// The app's records refer to files that go too.
    pub files: bool,
}

/// What a sync did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ran {
    /// Things changed on this phone.
    pub changed: usize,
    /// What went wrong, in plain words (also kept in the status).
    pub problem: Option<String>,
}

/// One sync at a time for each app's folder (background, Sync now, pairing's first sync).
static RUNNING: Mutex<Vec<std::path::PathBuf>> = Mutex::new(Vec::new());

/// Whether a sync is running now in the app kept in `keep`.
pub fn running(keep: &Keep) -> bool {
    RUNNING
        .lock()
        .map(|r| r.iter().any(|d| d == keep.dir()))
        .unwrap_or(false)
}

fn take_turn(keep: &Keep) -> bool {
    let Ok(mut r) = RUNNING.lock() else {
        return false;
    };
    if r.iter().any(|d| d == keep.dir()) {
        return false;
    }
    r.push(keep.dir().to_path_buf());
    true
}

fn end_turn(keep: &Keep) {
    if let Ok(mut r) = RUNNING.lock() {
        r.retain(|d| d != keep.dir());
    }
}

fn wait_ms(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// One sync: the app's things with every paired phone that can be found (for up to `listen_ms`) and the folder.
/// `open_folder` reaches the folder at its address; `backup_password` is the backup password, if set. `manual`: Sync
/// now (waits up to a minute for another sync, and says when the other phone wasn't found). Call away from the screen.
#[allow(clippy::too_many_arguments)]
pub fn run<'f>(
    keep: &Keep,
    app: &App<'_>,
    nearby: &dyn Nearby,
    open_folder: &dyn Fn(&str) -> Option<Box<dyn Folder + 'f>>,
    backup_password: &dyn Fn() -> Option<String>,
    listen_ms: i64,
    manual: bool,
    now: &(dyn Fn() -> i64 + Sync),
) -> Ran {
    if !keep.is_set_up(now()) {
        return Ran::default();
    }
    let tries = if manual { 240 } else { 20 };
    let mut turn = false;
    for _ in 0..tries {
        if take_turn(keep) {
            turn = true;
            break;
        }
        wait_ms(250);
    }
    if !turn {
        return Ran {
            changed: 0,
            problem: manual.then(|| "A sync is already running. Try again in a minute.".into()),
        };
    }
    let out = run_locked(
        keep,
        app,
        nearby,
        open_folder,
        backup_password,
        listen_ms,
        manual,
        now,
    );
    end_turn(keep);
    keep.change_status(|s| s.problem = out.problem.clone());
    out
}

#[allow(clippy::too_many_arguments)]
fn run_locked<'f>(
    keep: &Keep,
    app: &App<'_>,
    nearby: &dyn Nearby,
    open_folder: &dyn Fn(&str) -> Option<Box<dyn Folder + 'f>>,
    backup_password: &dyn Fn() -> Option<String>,
    listen_ms: i64,
    manual: bool,
    now: &(dyn Fn() -> i64 + Sync),
) -> Ran {
    let Some(ledger) = keep.ledger() else {
        return Ran::default();
    };
    let parts = app.files.then(|| keep.dir().join("parts"));
    let mut core = Core::new(
        ledger,
        app.collections.clone(),
        REFS.to_vec(),
        app.store,
        parts,
    );
    if !core.scan(now()) {
        return Ran {
            changed: 0,
            problem: core.problem.clone(),
        };
    }
    let mut problems: Vec<String> = Vec::new();
    let pairs: Vec<Paired> = keep
        .pairs(now())
        .into_iter()
        .chain(keep.unpaired(now()))
        .collect();
    if app.phone && !pairs.is_empty() {
        let at = now();
        let shared = Mutex::new(core);
        let o = phone_round(keep, app.app, &shared, &pairs, nearby, listen_ms, now);
        core = shared.into_inner().unwrap_or_else(|e| e.into_inner());
        if o.no_wifi {
            if manual {
                problems.push("This phone isn't on Wi-Fi. Syncing with your other phone needs both phones on the same Wi-Fi.".into());
            }
        } else {
            let paired = keep.pairs(now());
            keep.change_status(|s| {
                for p in &paired {
                    if o.synced.contains(&p.id) {
                        s.pair_sync.insert(p.id.clone(), at);
                        s.pair_problem.remove(&p.id);
                    } else if manual {
                        s.pair_problem.insert(p.id.clone(), "Not found on this Wi-Fi. Open the app on that phone and tap Sync now there too.".into());
                    }
                }
            });
            if let Some(p) = o.problem {
                problems.push(p);
            }
        }
    }
    if app.folder {
        if let Some(address) = keep.status().folder {
            let p = match open_folder(&address) {
                None => Some(
                    "Android no longer lets this app use the sync folder. Choose the folder again."
                        .to_string(),
                ),
                Some(dir) => folder_sync(keep, app, &mut core, dir.as_ref(), backup_password, now),
            };
            let at = now();
            keep.change_status(|s| match &p {
                None => {
                    s.folder_sync = at;
                    s.folder_problem = None;
                }
                Some(p) => s.folder_problem = Some(p.clone()),
            });
            if let Some(p) = p {
                problems.push(p);
            }
        }
    }
    if keep.save_ledger(&core.ledger).is_err() {
        problems.push("What was synced couldn't be noted on this phone.".into());
    }
    Ran {
        changed: core.changed,
        problem: problems.into_iter().next(),
    }
}

// ------------------------------------------------------------------ the folder

fn folder_sync(
    keep: &Keep,
    app: &App<'_>,
    core: &mut Core<'_>,
    dir: &dyn Folder,
    backup_password: &dyn Fn() -> Option<String>,
    now: &(dyn Fn() -> i64 + Sync),
) -> Option<String> {
    let lock = keep.lock();
    let pw = match lock {
        Lock::None => None,
        Lock::Own => keep.folder_password(),
        Lock::Backup => backup_password(),
    };
    if lock != Lock::None && pw.is_none() {
        return Some(if lock == Lock::Backup {
            "The sync files are locked with the backup password, but it isn't set. Set it in Backups, or choose another password.".into()
        } else {
            "The sync files need a password. Set one on this page.".into()
        });
    }
    let key_for = |salt: &[u8], rounds: u32| -> Option<Key> {
        if let Some(k) = keep.folder_key(salt, rounds) {
            return Some(k);
        }
        let p = pw.as_deref()?;
        let k = plenty_crypto::locked::password_key(p, salt, rounds);
        keep.keep_folder_key(salt, rounds, &k);
        Some(k)
    };
    let salt = (lock != Lock::None).then(|| keep.own_salt());
    let own_key = salt.as_deref().and_then(|s| key_for(s, ROUNDS));
    if lock != Lock::None && own_key.is_none() {
        return Some("The sync files couldn't be locked.".into());
    }
    let own = match (&own_key, &salt) {
        (Some(key), Some(salt)) => Some(FileLock {
            key,
            salt,
            rounds: ROUNDS,
        }),
        _ => None,
    };
    let locking = Locking {
        own,
        key_for: &key_for,
    };
    let st = keep.status();
    let mut memory = Memory {
        seen: st.folder_seen,
        written: st.folder_written,
    };
    let r = folder_round(core, app.app, app.name, dir, &locking, &mut memory, now());
    keep.change_status(|s| {
        s.folder_seen = memory.seen;
        s.folder_written = memory.written;
    });
    r.problem
}

/// Stops syncing through the folder: this phone's file is taken out of it and the folder forgotten.
pub fn stop_folder(keep: &Keep, app: &str, dir: Option<&dyn Folder>) {
    if let Some(d) = dir {
        let _ = d.remove(None, &plenty_crypto::folder::file_name(app, &keep.me()));
    }
    keep.set_folder(None, None);
    keep.clear_folder_keys();
}

/// Whether the folder's files can be locked now (there's a password to lock them with).
pub fn has_password(keep: &Keep, backup_password_set: bool) -> bool {
    match keep.lock() {
        Lock::None => true,
        Lock::Own => keep.folder_password().is_some(),
        Lock::Backup => backup_password_set,
    }
}

// ------------------------------------------------------------------ your other phone

struct PhoneOutcome {
    synced: HashSet<String>,
    problem: Option<String>,
    no_wifi: bool,
}

/// This phone's side of a round, shared between the phone that listens and the one that connects.
struct Shared<'k, 'c, 'a> {
    core: &'c Mutex<Core<'a>>,
    keep: &'k Keep,
    now: &'k (dyn Fn() -> i64 + Sync),
}

impl<'c, 'a> Shared<'_, 'c, 'a> {
    fn core(&self) -> std::sync::MutexGuard<'c, Core<'a>> {
        self.core.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Side for Shared<'_, '_, '_> {
    fn outgoing(&mut self, pair: &Link) -> (Vec<Item>, i64) {
        Side::outgoing(&mut *self.core(), pair)
    }
    fn delivered(&mut self, pair: &Link, mark: i64) {
        let mut c = self.core();
        Side::delivered(&mut *c, pair, mark);
        let _ = self.keep.save_ledger(&c.ledger);
    }
    fn take(&mut self, pair: &Link, items: Vec<Item>) -> bool {
        let mut c = self.core();
        let ok = Side::take(&mut *c, pair, items);
        let _ = self.keep.save_ledger(&c.ledger);
        ok
    }
    fn unpaired(&mut self, pair: &Link) {
        // unpaired here: the other phone knows now. Unpaired there: this phone forgets it too.
        if pair.gone {
            self.keep.told(&pair.id, (self.now)());
        } else {
            self.keep.remove_pair(&pair.id, false, (self.now)());
            self.core().ledger.forget(&pair.peer());
        }
    }
    fn files(&mut self) -> Option<&mut dyn Files> {
        if Side::files(&mut *self.core()).is_some() {
            Some(self)
        } else {
            None
        }
    }
}

impl Files for Shared<'_, '_, '_> {
    fn wanted(&mut self) -> Vec<Want> {
        self.core().wanted()
    }
    fn sendable(&mut self, hash: &str) -> Option<u64> {
        self.core().sendable(hash)
    }
    fn open(&mut self, hash: &str, from: u64) -> Option<Box<dyn Read>> {
        self.core().open(hash, from)
    }
    fn begin(&mut self, hash: &str, from: u64) -> std::io::Result<()> {
        self.core().begin(hash, from)
    }
    fn append(&mut self, hash: &str, bytes: &[u8]) -> std::io::Result<()> {
        self.core().append(hash, bytes)
    }
    fn finish(&mut self, hash: &str, size: u64) -> bool {
        self.core().finish(hash, size)
    }
    fn max_size(&self) -> u64 {
        self.core().max_size()
    }
}

fn day_of(ms: i64) -> i64 {
    ms.div_euclid(DAY_MS)
}

fn phone_round(
    keep: &Keep,
    app: &str,
    core: &Mutex<Core<'_>>,
    pairs: &[Paired],
    nearby: &dyn Nearby,
    listen_ms: i64,
    now: &(dyn Fn() -> i64 + Sync),
) -> PhoneOutcome {
    let none = |no_wifi: bool, problem: Option<String>| PhoneOutcome {
        synced: HashSet::new(),
        problem,
        no_wifi,
    };
    let Some(host) = nearby.local_address() else {
        return none(true, None);
    };
    let links: Vec<Link> = pairs
        .iter()
        .map(|p| Link {
            id: p.id.clone(),
            app_key: pairing::app_key(&p.root, app).bytes().to_vec(),
            gone: p.gone(),
        })
        .collect();
    let server = TcpListener::bind((host, port(app))).or_else(|_| TcpListener::bind((host, 0)));
    let Ok(server) = server else {
        return none(
            false,
            Some("This phone couldn't listen on the Wi-Fi.".into()),
        );
    };
    let _ = server.set_nonblocking(true);
    let listen_port = server.local_addr().map(|a| a.port()).unwrap_or(0);
    let deadline = now() + listen_ms;
    let until = deadline + files_ms(listen_ms);
    let day = day_of(now());
    let names: Vec<String> = pairs
        .iter()
        .zip(&links)
        .map(|(p, l)| pairing::discovery_name(&l.app_key, day, &format!("s{}", p.side)))
        .collect();
    let advertised = nearby.advertise(&names, listen_port);
    let done: Mutex<HashSet<String>> = Mutex::new(HashSet::new());
    let problem: Mutex<Option<String>> = Mutex::new(None);
    let stop = AtomicBool::new(false);
    let count = || done.lock().map(|d| d.len()).unwrap_or(0);
    let finished = |id: &str, ip: IpAddr| {
        if let Ok(mut d) = done.lock() {
            d.insert(id.to_string());
        }
        if let IpAddr::V4(v4) = ip {
            keep.set_address(id, &v4.to_string(), now());
        }
    };
    std::thread::scope(|scope| {
        // listening: paired phones that find this one
        scope.spawn(|| {
            let mut strangers = 0;
            while !stop.load(Ordering::Relaxed)
                && now() < deadline
                && count() < links.len()
                && strangers < MAX_STRANGERS
            {
                let (mut client, from) = match server.accept() {
                    Ok(c) => c,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        wait_ms(200);
                        continue;
                    }
                    Err(_) => break,
                };
                if !nearby.allows(from.ip()) {
                    strangers += 1;
                    continue;
                }
                let _ = client.set_nonblocking(false);
                let _ = client.set_read_timeout(Some(READ_TIMEOUT));
                let _ = client.set_write_timeout(Some(READ_TIMEOUT));
                let Ok(mut out) = client.try_clone() else {
                    continue;
                };
                let left: Vec<Link> = {
                    let d = done.lock().map(|d| d.clone()).unwrap_or_default();
                    links
                        .iter()
                        .filter(|l| !d.contains(&l.id))
                        .cloned()
                        .collect()
                };
                let mut side = Shared { core, keep, now };
                match respond(&mut client, &mut out, &left, &mut side, until, now) {
                    Ok(r) => finished(&r.pair, from.ip()),
                    Err(WireError::Refused(_)) => strangers += 1,
                    // a dropped connection: the paired phone tries again, or the next round does
                    Err(WireError::Io(_)) => {}
                }
            }
        });
        // connecting: to paired phones that are listening
        let mut look_for: BTreeMap<String, String> = BTreeMap::new();
        for (p, l) in pairs.iter().zip(&links) {
            for d in day - 1..=day + 1 {
                look_for.insert(
                    pairing::discovery_name(&l.app_key, d, &format!("s{}", 1 - p.side.clamp(0, 1))),
                    l.id.clone(),
                );
            }
        }
        let wanted: Vec<String> = look_for.keys().cloned().collect();
        let found = nearby.look(&wanted, LOOK_MS);
        for (p, l) in pairs.iter().zip(&links) {
            if now() > deadline || done.lock().map(|d| d.contains(&l.id)).unwrap_or(true) {
                continue;
            }
            let mut places: Vec<SocketAddr> = found
                .iter()
                .filter(|(n, _)| look_for.get(n) == Some(&l.id))
                .map(|(_, a)| *a)
                .collect();
            if let Some(ip) = p.addr.as_deref().and_then(|a| a.parse::<IpAddr>().ok()) {
                places.push(SocketAddr::new(ip, port(app)));
            }
            let mut seen = HashSet::new();
            places.retain(|a| {
                nearby.allows(a.ip())
                    && !(a.ip() == IpAddr::V4(host) && a.port() == listen_port)
                    && seen.insert(*a)
            });
            for place in places {
                if done.lock().map(|d| d.contains(&l.id)).unwrap_or(true) {
                    break;
                }
                let Ok(mut s) = TcpStream::connect_timeout(&place, CONNECT_TIMEOUT) else {
                    continue;
                };
                let _ = s.set_read_timeout(Some(READ_TIMEOUT));
                let _ = s.set_write_timeout(Some(READ_TIMEOUT));
                let Ok(mut out) = s.try_clone() else {
                    continue;
                };
                let mut side = Shared { core, keep, now };
                match initiate(&mut s, &mut out, l, &mut side, until, now) {
                    Ok(r) => finished(&r.pair, place.ip()),
                    Err(WireError::Refused(_)) => {
                        if let Ok(mut pr) = problem.lock() {
                            *pr = Some("Your other phone didn't recognise this one. Pair the two phones again.".into());
                        }
                    }
                    Err(WireError::Io(_)) => {}
                }
            }
        }
        // then wait for the others to find this phone, until the round's time is up
        while count() < links.len() && now() < deadline {
            wait_ms(250);
        }
        stop.store(true, Ordering::Relaxed);
    });
    drop(advertised);
    let synced = done.into_inner().unwrap_or_default();
    let problem = problem
        .into_inner()
        .ok()
        .flatten()
        .or_else(|| core.lock().ok().and_then(|c| c.problem.clone()));
    PhoneOutcome {
        synced,
        problem,
        no_wifi: false,
    }
}

// ------------------------------------------------------------------ pairing

/// Why pairing didn't work (the app says it in its words: `plenty_sync_*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairProblem {
    /// This phone isn't on Wi-Fi (`plenty_sync_no_wifi`).
    NoWifi,
    /// Not a pairing code (`plenty_sync_not_a_code`).
    NotACode,
    /// Another app's code (`plenty_sync_other_app`), with its app.
    OtherApp(String),
    /// The other phone couldn't be reached (`plenty_sync_cant_connect`).
    CantConnect,
    /// The code was this phone's own (`plenty_sync_itself`).
    Itself,
    /// Not paired: the codes didn't match, or someone said no, or nobody came (`plenty_sync_not_paired`).
    NotPaired,
    /// Stopped before anyone connected.
    Stopped,
}

fn keep_pair(
    keep: &Keep,
    p: &mut super::wire::Pairing<'_>,
    side: i32,
    addr: Option<IpAddr>,
    now: i64,
) -> Result<String, PairProblem> {
    let name = p.peer_name.clone();
    keep.add_pair(
        Paired {
            id: pairing::pair_id(p.root.bytes()),
            peer: p.peer.clone(),
            name: name.clone(),
            root: p.root.bytes().to_vec(),
            created: now,
            addr: addr.map(|a| a.to_string()),
            side,
            gone_at: 0,
        },
        now,
    )
    .map_err(|_| PairProblem::NotPaired)?;
    Ok(name)
}

/// This phone shows the code: `show(link)` puts the QR code up; once the other phone connects, `check(name, code)`
/// asks the person whether the six digits match (it may wait for them). Kept once both people say yes; gives the
/// other phone's name. `stop` ends it early (the code closed). Call away from the screen.
#[allow(clippy::too_many_arguments)]
pub fn pair_show(
    keep: &Keep,
    app: &str,
    my_name: &str,
    nearby: &dyn Nearby,
    show: &dyn Fn(&str),
    check: &dyn Fn(&str, &str) -> bool,
    stop: &AtomicBool,
    now: &dyn Fn() -> i64,
) -> Result<String, PairProblem> {
    let host = nearby.local_address().ok_or(PairProblem::NoWifi)?;
    let server = TcpListener::bind((host, 0)).map_err(|_| PairProblem::NoWifi)?;
    let _ = server.set_nonblocking(true);
    let secret = new_secret();
    let offer = PairOffer {
        host: host.to_string(),
        port: server
            .local_addr()
            .map(|a| a.port())
            .map_err(|_| PairProblem::NoWifi)?,
        secret: random_bytes(SECRET),
        key: spki(&secret.public_key()),
        app: app.to_string(),
        name: my_name.to_string(),
    };
    show(&offer.link());
    let me = keep.me();
    let until = now() + CODE_MS;
    let mut strangers = 0;
    while now() < until && strangers < 10 {
        if stop.load(Ordering::Relaxed) {
            return Err(PairProblem::Stopped);
        }
        let (mut client, from) = match server.accept() {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                wait_ms(200);
                continue;
            }
            Err(_) => break,
        };
        if !nearby.allows(from.ip()) {
            strangers += 1;
            continue;
        }
        let _ = client.set_nonblocking(false);
        let _ = client.set_read_timeout(Some(READ_TIMEOUT));
        let (Ok(mut out), Ok(ctl)) = (client.try_clone(), client.try_clone()) else {
            continue;
        };
        let mut p = match pair_answer(&mut client, &mut out, &offer, &secret, &me, my_name) {
            Ok(p) if p.peer != me => p,
            _ => {
                strangers += 1;
                continue;
            }
        };
        // the code is used: nobody else can connect now
        drop(server);
        let yes = check(&p.peer_name, &p.code);
        // the other person may take a while to look
        let _ = ctl.set_read_timeout(Some(Duration::from_secs(180)));
        let ok = p.confirm(yes).unwrap_or(false);
        if !ok {
            return Err(PairProblem::NotPaired);
        }
        return keep_pair(keep, &mut p, 0, Some(from.ip()), now());
    }
    Err(PairProblem::NotPaired)
}

/// This phone scanned the other's code (`text`): connects, `check(name, code)` asks the person whether the six digits
/// match. Kept once both people say yes; gives the other phone's name. Call away from the screen.
pub fn pair_scan(
    keep: &Keep,
    app: &str,
    my_name: &str,
    nearby: &dyn Nearby,
    text: &str,
    check: &dyn Fn(&str, &str) -> bool,
    now: &dyn Fn() -> i64,
) -> Result<String, PairProblem> {
    let offer = PairOffer::parse(text).ok_or(PairProblem::NotACode)?;
    let ip: IpAddr = offer.host.parse().map_err(|_| PairProblem::NotACode)?;
    if !nearby.allows(ip) {
        return Err(PairProblem::NotACode);
    }
    if offer.app != app {
        return Err(PairProblem::OtherApp(offer.app));
    }
    nearby.local_address().ok_or(PairProblem::NoWifi)?;
    let me = keep.me();
    let mut s =
        TcpStream::connect_timeout(&SocketAddr::new(ip, offer.port), Duration::from_secs(6))
            .map_err(|_| PairProblem::CantConnect)?;
    let _ = s.set_read_timeout(Some(READ_TIMEOUT));
    let mut out = s.try_clone().map_err(|_| PairProblem::CantConnect)?;
    let ctl = s.try_clone().map_err(|_| PairProblem::CantConnect)?;
    let mut p =
        pair_ask(&mut s, &mut out, &offer, &me, my_name).map_err(|_| PairProblem::CantConnect)?;
    if p.peer == me {
        return Err(PairProblem::Itself);
    }
    let yes = check(&p.peer_name, &p.code);
    let _ = ctl.set_read_timeout(Some(Duration::from_secs(180)));
    if !p.confirm(yes).unwrap_or(false) {
        return Err(PairProblem::NotPaired);
    }
    keep_pair(keep, &mut p, 1, Some(ip), now())
}

/// Uses another Plenty app's pairing in this one (the Kotlin `PairFamily.use`): the other phone's app takes it too.
pub fn use_pairing(keep: &Keep, p: &crate::family::Pairing, now: i64) -> Result<(), String> {
    keep.add_pair(
        Paired {
            id: p.id.clone(),
            peer: String::new(),
            name: p.name.clone(),
            root: p.root.clone(),
            created: now,
            addr: None,
            side: p.side,
            gone_at: 0,
        },
        now,
    )
}

/// This app's pairings, for another Plenty app to offer (the door's `pairs`).
pub fn pairings(keep: &Keep, now: i64) -> Vec<crate::family::Pairing> {
    keep.pairs(now)
        .into_iter()
        .map(|p| crate::family::Pairing {
            id: p.id,
            name: p.name,
            root: p.root,
            side: p.side,
            created: p.created,
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn the_port_is_the_kotlins() {
        // "clock".hashCode() = 94755854 in Java
        assert_eq!(java_hash("clock"), 94_755_854);
        assert_eq!(port("clock"), 41_000 + (94_755_854 % 2_000) as u16);
        assert_eq!(java_hash(""), 0);
    }

    #[test]
    fn rounds_meet_on_the_quarter_hour() {
        let q = 15 * 60_000;
        assert_eq!(delay_to_slot(0, 15), q);
        assert_eq!(delay_to_slot(q - 10_000, 15), q + 10_000);
        assert_eq!(delay_to_slot(q - 60_000, 15), 60_000);
        assert_eq!(delay_to_slot(5, 60), 60 * 60_000 - 5);
    }

    #[test]
    fn only_phones_on_this_wifi() {
        assert!(nearby("192.168.1.4".parse().unwrap()));
        assert!(nearby("10.0.0.2".parse().unwrap()));
        assert!(nearby("169.254.3.3".parse().unwrap()));
        assert!(!nearby("127.0.0.1".parse().unwrap()));
        assert!(!nearby("8.8.8.8".parse().unwrap()));
    }
}
