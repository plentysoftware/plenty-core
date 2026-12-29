//! Casting to a TV on the home Wi-Fi without Google (Plenty Core 0.35.0; approved 26 December 2026: "use what FUTO
//! uses"): FCast receivers (FUTO's, for Android TV, Linux, webOS and Tizen) and every Chromecast and Google TV
//! through its built-in media player (Google's Default Media Receiver), with FUTO's MIT FCast sender library
//! (`fcast-sender-sdk`). No Google library and no Play services: it works on GrapheneOS and CalyxOS phones. The TV
//! fetches what it plays from the address it's given, so nothing passes through the phone.
//!
//! **Not yet proven** ([`PROVEN`]): it hasn't been tried on a real Chromecast or FCast receiver yet. Until it has,
//! no app shows casting to people; the sample's row looks for TVs only. Not done (the library doesn't): AirPlay,
//! DLNA, a TV maker's own casting.
//!
//! ```no_run
//! let cast = plenty_cast::Caster::new().unwrap();
//! cast.find(|tv| println!("found {}", tv.name), |gone| println!("{gone} went"));
//! ```
//!
//! Finding TVs uses mDNS on the Wi-Fi; an Android app also holds the Wi-Fi's multicast lock while it looks
//! (`plenty_shell::nearby::Multicast::hold(&phone, "plenty-cast")`, kept for as long as the Caster looks; Plenty
//! Core 0.35.1). Casting stays on the home network: in Going online it's under "Your own", as "TVs on
//! your Wi-Fi".

use std::sync::Arc;

use fcast_sender_sdk::context::CastContext;
use fcast_sender_sdk::device::{
    CastingDevice, DeviceConnectionState, DeviceEventHandler, DeviceInfo, LoadRequest, MediaTrack,
    MediaTrackType, Metadata, PlaybackState, ProtocolType, QueueState, ReceiverError, Source,
    TrackList,
};
use fcast_sender_sdk::DeviceDiscovererEventHandler;

/// Whether casting has been tried on a real Chromecast and an FCast receiver (find, play an HLS stream, seek,
/// subtitles, the phone locked). False until then: apps keep it out of sight.
pub const PROVEN: bool = false;

/// The credit for About and the README.
pub const CREDIT: &str = "FCast sender library, FUTO, MIT";

/// What kind of TV it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An FCast receiver.
    FCast,
    /// A Chromecast, a Google TV or a TV with Chromecast built in.
    Chromecast,
}

impl Kind {
    fn protocol(self) -> ProtocolType {
        match self {
            Kind::FCast => ProtocolType::FCast,
            Kind::Chromecast => ProtocolType::Chromecast,
        }
    }

    fn of(p: &ProtocolType) -> Kind {
        match p {
            ProtocolType::FCast => Kind::FCast,
            ProtocolType::Chromecast => Kind::Chromecast,
        }
    }
}

/// A TV found on the Wi-Fi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tv {
    /// Its name, as the TV gives it ("Living room TV").
    pub name: String,
    /// What it speaks.
    pub kind: Kind,
    /// Where it is.
    pub addresses: Vec<std::net::IpAddr>,
    /// Its port.
    pub port: u16,
}

impl Tv {
    fn from_info(i: &DeviceInfo) -> Tv {
        Tv {
            name: i.name.clone(),
            kind: Kind::of(&i.protocol),
            addresses: i.addresses.iter().map(std::net::IpAddr::from).collect(),
            port: i.port,
        }
    }

    fn info(&self) -> DeviceInfo {
        DeviceInfo {
            name: self.name.clone(),
            protocol: self.kind.protocol(),
            addresses: self
                .addresses
                .iter()
                .map(fcast_sender_sdk::IpAddr::from)
                .collect(),
            port: self.port,
            txt_records: std::collections::HashMap::new(),
        }
    }
}

/// What the TV says while it plays.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Connecting (or again, after the Wi-Fi dropped).
    Connecting,
    /// Connected.
    Connected,
    /// Gone.
    Disconnected,
    /// What it's doing now.
    State(Playing),
    /// Where it's up to (seconds).
    Time(f64),
    /// How long the item is (seconds).
    Duration(f64),
    /// Its volume, 0 to 1.
    Volume(f64),
    /// Playing was stopped.
    Stopped,
    /// It couldn't play, in the TV's words.
    Error(String),
}

/// What the TV is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Playing {
    /// Nothing loaded.
    Idle,
    /// Loading.
    Buffering,
    /// Playing.
    Playing,
    /// Paused.
    Paused,
    /// It played to the end.
    Ended,
}

fn playing(s: &PlaybackState) -> Playing {
    match s {
        PlaybackState::Idle => Playing::Idle,
        PlaybackState::Buffering => Playing::Buffering,
        PlaybackState::Playing => Playing::Playing,
        PlaybackState::Paused => Playing::Paused,
        PlaybackState::Ended => Playing::Ended,
    }
}

fn connection(s: &DeviceConnectionState) -> Event {
    match s {
        DeviceConnectionState::Disconnected => Event::Disconnected,
        DeviceConnectionState::Connecting | DeviceConnectionState::Reconnecting => {
            Event::Connecting
        }
        DeviceConnectionState::Connected { .. } => Event::Connected,
    }
}

type Tell = Arc<dyn Fn(Event) + Send + Sync>;

struct Events(Tell);

impl DeviceEventHandler for Events {
    fn connection_state_changed(&self, state: DeviceConnectionState) {
        (self.0)(connection(&state));
    }
    fn volume_changed(&self, volume: f64) {
        (self.0)(Event::Volume(volume));
    }
    fn time_changed(&self, time: f64) {
        (self.0)(Event::Time(time));
    }
    fn playback_state_changed(&self, state: PlaybackState) {
        (self.0)(Event::State(playing(&state)));
    }
    fn duration_changed(&self, duration: f64) {
        (self.0)(Event::Duration(duration));
    }
    fn speed_changed(&self, _speed: f64) {}
    fn source_changed(&self, _source: Source) {}
    fn playback_stopped(&self) {
        (self.0)(Event::Stopped);
    }
    fn playback_error(&self, message: String) {
        (self.0)(Event::Error(message));
    }
    fn tracks_available(&self, _tracks: Vec<MediaTrack>) {}
    fn track_selected(&self, _id: Option<u32>, _typ: MediaTrackType) {}
    fn tracks_changed(&self, _tracks: TrackList) {}
    fn queue_changed(&self, _queue: QueueState) {}
    fn command_error(&self, error: ReceiverError) {
        (self.0)(Event::Error(format!("{error:?}")));
    }
}

type Found = Arc<dyn Fn(Tv) + Send + Sync>;
type Gone = Arc<dyn Fn(String) + Send + Sync>;

struct Finder(Found, Gone);

impl DeviceDiscovererEventHandler for Finder {
    fn device_available(&self, device_info: DeviceInfo) {
        (self.0)(Tv::from_info(&device_info));
    }
    fn device_removed(&self, device_name: String) {
        (self.1)(device_name);
    }
    fn device_changed(&self, device_info: DeviceInfo) {
        (self.0)(Tv::from_info(&device_info));
    }
}

/// Casting: one per app, kept while the person's Play on is open (it runs its own small thread).
pub struct Caster {
    ctx: CastContext,
}

impl Caster {
    /// Starts casting's own thread.
    pub fn new() -> Result<Caster, String> {
        CastContext::new()
            .map(|ctx| Caster { ctx })
            .map_err(|e| format!("casting couldn't start ({e:?})"))
    }

    /// Looks for TVs on the Wi-Fi until the caster is dropped: `found` for each one (and when one changes),
    /// `gone` with the name of one that went.
    pub fn find(
        &self,
        found: impl Fn(Tv) + Send + Sync + 'static,
        gone: impl Fn(String) + Send + Sync + 'static,
    ) {
        self.ctx
            .start_discovery(Arc::new(Finder(Arc::new(found), Arc::new(gone))));
    }

    /// Connects to a TV, telling `events` what it does.
    pub fn connect(
        &self,
        tv: &Tv,
        events: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Remote, String> {
        let dev = self.ctx.create_device_from_info(tv.info());
        dev.connect(None, Arc::new(Events(Arc::new(events))), 2_000)
            .map_err(|e| e.to_string())?;
        Ok(Remote { dev })
    }
}

/// A connected TV.
pub struct Remote {
    dev: Arc<dyn CastingDevice>,
}

impl Remote {
    /// Plays `url` (the TV fetches it: an mp4, an HLS or DASH address), titled `title`, from `at` seconds.
    pub fn play(&self, url: &str, content_type: &str, title: &str, at: f64) -> Result<(), String> {
        let metadata = (!title.is_empty()).then(|| Metadata {
            title: Some(title.to_string()),
            thumbnail_url: None,
        });
        self.dev
            .load(
                LoadRequest::Video {
                    content_type: content_type.to_string(),
                    url: url.to_string(),
                    resume_position: at.max(0.0),
                    speed: None,
                    volume: None,
                    metadata,
                    request_headers: None,
                },
                Some(1_000),
            )
            .map_err(|e| e.to_string())
    }

    /// Pauses.
    pub fn pause(&self) -> Result<(), String> {
        self.dev.pause_playback().map_err(|e| e.to_string())
    }

    /// Plays on.
    pub fn resume(&self) -> Result<(), String> {
        self.dev.resume_playback().map_err(|e| e.to_string())
    }

    /// Goes to `seconds`.
    pub fn seek(&self, seconds: f64) -> Result<(), String> {
        self.dev.seek(seconds.max(0.0)).map_err(|e| e.to_string())
    }

    /// Sets the TV's volume (0 to 1).
    pub fn volume(&self, v: f64) -> Result<(), String> {
        self.dev
            .change_volume(v.clamp(0.0, 1.0))
            .map_err(|e| e.to_string())
    }

    /// Stops playing (the TV goes back to its own screen).
    pub fn stop(&self) -> Result<(), String> {
        self.dev.stop_playback().map_err(|e| e.to_string())
    }

    /// Lets the TV go.
    pub fn disconnect(&self) -> Result<(), String> {
        self.dev.disconnect().map_err(|e| e.to_string())
    }
}

/// The plain words for a kind of TV.
pub fn kind_words(kind: Kind) -> &'static str {
    match kind {
        Kind::FCast => "FCast",
        Kind::Chromecast => "Chromecast",
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_tv_survives_the_library_and_back() {
        let tv = Tv {
            name: "Living room TV".into(),
            kind: Kind::Chromecast,
            addresses: vec!["192.168.1.30".parse().unwrap()],
            port: 8009,
        };
        assert_eq!(Tv::from_info(&tv.info()), tv);
        let f = Tv {
            kind: Kind::FCast,
            port: 46899,
            ..tv.clone()
        };
        assert_eq!(Tv::from_info(&f.info()), f);
        assert_eq!(kind_words(Kind::FCast), "FCast");
    }

    #[test]
    fn what_the_tv_says_comes_through() {
        assert_eq!(playing(&PlaybackState::Paused), Playing::Paused);
        assert_eq!(playing(&PlaybackState::Ended), Playing::Ended);
        assert_eq!(
            connection(&DeviceConnectionState::Reconnecting),
            Event::Connecting
        );
        assert_eq!(
            connection(&DeviceConnectionState::Disconnected),
            Event::Disconnected
        );
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let s = seen.clone();
        let e = Events(Arc::new(move |ev| s.lock().unwrap().push(ev)));
        e.time_changed(12.5);
        e.playback_state_changed(PlaybackState::Playing);
        e.playback_error("Not supported".into());
        assert_eq!(
            *seen.lock().unwrap(),
            vec![
                Event::Time(12.5),
                Event::State(Playing::Playing),
                Event::Error("Not supported".into())
            ]
        );
    }

    #[test]
    fn casting_starts_and_stops() {
        let c = Caster::new().unwrap();
        // finding runs on casting's own thread; nothing is found on a computer with no TVs, and dropping stops it
        c.find(|_| {}, |_| {});
        drop(c);
    }
}
