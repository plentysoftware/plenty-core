//! The alarms bridge (docs/SHELL.md "Alarms and ringing"): the app plans its rings, the shell sets each with Android's
//! own alarm clock (`AlarmManager.setAlarmClock`, which Do Not Disturb lets through and which shows in the status
//! bar), rings them, and hands every firing and every button to the app's `alarm` hook.
//!
//! The plan is a small JSON file ([`PLAN_FILE`]) in device-protected storage ([`crate::device`]), written only by the
//! shell's Java (`PlentyAlarm`), so the rings are set again after a restart before the phone is first unlocked, when
//! the app's usual storage can't be read and its Rust may not even have started. Each [`Ring`] carries everything
//! needed to ring it: its words, sound, fade, vibration and when to stop. A ring that fires is taken out of the plan;
//! one whose time passed while the phone was off is handed to the app as [`Event::Missed`] after the restart.

use serde::{Deserialize, Serialize};

/// The plan's file name, in the app's device-protected files folder (the shell's `PlentyAlarm` reads the same name).
pub const PLAN_FILE: &str = "plenty_rings.json";

/// The quietest a fading sound starts at: never 0, so a ring is never silent, even for its first seconds.
pub const FADE_FROM_MIN: f32 = 0.05;

/// The longest a fade may take (ten minutes).
pub const FADE_SECS_MAX: u32 = 600;

/// The longest "Stop ringing after" may be (a day).
pub const STOP_AFTER_MAX: u32 = 1440;

/// The longest a ring's id may be.
pub const ID_MAX: usize = 200;

/// The longest a ring's words may be (title, text and each button), in characters.
pub const WORDS_MAX: usize = 300;

/// A vibration waveform, as Android's `VibrationEffect.createWaveform` takes it, repeated from the start while the
/// ring lasts. The app gives the timings (Clock's five patterns are Clock's own); the shell only checks them.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Vibration {
    /// Off, on, off, on… in milliseconds, starting with a pause (often 0). Empty: no vibration.
    #[serde(default)]
    pub timings: Vec<i64>,
    /// The strength of each step, 0 (off) to 255; empty for the phone's own strength. When given, one per timing.
    /// Phones without strength control use the timings alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub amplitudes: Vec<i32>,
}

impl Vibration {
    /// No vibration.
    pub fn none() -> Vibration {
        Vibration::default()
    }

    /// A waveform from its timings (and strengths, or an empty list), checked: up to 64 steps, each up to a minute,
    /// with some vibrating in it; strengths 0 to 255, one per timing.
    pub fn new(timings: &[i64], amplitudes: &[i32]) -> Result<Vibration, String> {
        let v = Vibration {
            timings: timings.to_vec(),
            amplitudes: amplitudes.to_vec(),
        };
        v.check()?;
        Ok(v)
    }

    /// Whether this is no vibration at all.
    pub fn is_none(&self) -> bool {
        self.timings.is_empty()
    }

    /// Why this waveform can't be played, if it can't.
    pub fn check(&self) -> Result<(), String> {
        if self.timings.is_empty() {
            return if self.amplitudes.is_empty() {
                Ok(())
            } else {
                Err("a vibration has strengths but no timings".into())
            };
        }
        if self.timings.len() > 64 {
            return Err("a vibration has more than 64 steps".into());
        }
        if self.timings.iter().any(|t| !(0..=60_000).contains(t)) {
            return Err("a vibration step is under 0 or over a minute long".into());
        }
        if !self.amplitudes.is_empty() && self.amplitudes.len() != self.timings.len() {
            return Err("a vibration needs one strength for each timing".into());
        }
        if self.amplitudes.iter().any(|a| !(0..=255).contains(a)) {
            return Err("a vibration strength is outside 0 to 255".into());
        }
        // something has to vibrate: an "on" step (every second one) longer than 0, with strength when strengths are given
        let vibrates = self.timings.iter().enumerate().any(|(i, t)| {
            let on = if self.amplitudes.is_empty() {
                i % 2 == 1
            } else {
                self.amplitudes.get(i).copied().unwrap_or(0) > 0
            };
            on && *t > 0
        });
        if !vibrates {
            return Err("a vibration never vibrates".into());
        }
        Ok(())
    }

    /// One round of the pattern, in milliseconds.
    pub fn round_ms(&self) -> i64 {
        self.timings.iter().sum()
    }
}

/// One planned ring: when, and everything the shell needs to ring it without the app (before the first unlock, or
/// with the app's Rust not started). The words are the app's (the shell has none of its own); they stay on the
/// phone, in device-protected storage, and are never written to the log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ring {
    /// The app's own id for this ring (Clock: the alarm's id, or a snooze's or a timer's). Setting a ring with the
    /// same id again replaces it.
    pub id: String,
    /// When it rings, in milliseconds since 1970 (UTC).
    pub at: i64,
    /// The ringing screen's and notification's title ("Alarm").
    pub title: String,
    /// The line under it (the time and the label).
    pub text: String,
    /// The Snooze button's words; empty for no Snooze button ("No snoozes left").
    pub snooze: String,
    /// The Stop button's words.
    pub stop: String,
    /// The sound: a `content://`, `file://` or `android.resource://` address; empty for the phone's alarm sound. If it
    /// can't be played, the phone's alarm sound plays instead, then any sound the phone has: never silence.
    pub sound: String,
    /// Get louder slowly: seconds from [`Ring::fade_from`] to full; 0 for full straight away.
    pub fade_secs: u32,
    /// Where a fade starts, from [`FADE_FROM_MIN`] to 1 (of the alarm volume the person set).
    pub fade_from: f32,
    /// The vibration, repeated while it rings; [`Vibration::none`] for none.
    pub vibration: Vibration,
    /// Stop ringing after this many minutes (the sound and vibration only: planned rings are never touched); 0 for
    /// never.
    pub stop_after_min: u32,
    /// Hand [`Event::Flipped`] to the app when the phone is turned face down while it rings.
    pub flip: bool,
    /// Hand [`Event::Shaken`] to the app for each firm shake while it rings.
    pub shake: bool,
    /// The ringing screen's colour, `0xRRGGBB` (the app colour, as last seen).
    pub background: u32,
    /// Its buttons' colour, `0xRRGGBB`.
    pub accent: u32,
    /// The notification channel it rings through (made by the app first, with the Kotlin app's id: Clock's
    /// `ringing`).
    pub channel: String,
    /// The place the status bar's alarm icon opens the app at (`plenty_open`, as a widget's), such as `alarms`.
    pub open: String,
    /// Open the app itself over the lock screen (at the place `ringing`) instead of the shell's plain ringing screen,
    /// once the phone has been unlocked since it started. Before that, the plain one always shows.
    pub app_screen: bool,
    /// With [`Ring::app_screen`] (and unlocked since the start): the notification's Stop opens the app's ringing
    /// screen instead of stopping, for an alarm that must be proved awake first (Clock's "Prove you're awake").
    /// Before the first unlock the plain screen shows and Stop always stops.
    pub stop_opens: bool,
    /// Hand the sound to another Plenty app (Plenty Core 0.33.0: Plenty Clock waking you to Plenty Music). The shell
    /// asks that app to play, from the ringing screen (or [`crate::ring::hand_over`] from the app's own); the ring
    /// still vibrates and shows. If the other app hasn't said it's playing within [`HAND_OVER_WAIT_SECS`], or says it
    /// can't, or the phone hasn't been unlocked since it started (the other app can't run before), the ring's own
    /// sound plays instead: never silence. A snooze tells the other app to pause.
    pub hand_over: Option<HandOver>,
    /// How the shell's plain ringing screen looks (Plenty Core 0.35.2): an alarm's (the time, big), or a lost
    /// phone's (K10: no time, the finder's line big, one big Stop ringing, no Snooze).
    pub look: RingLook,
}

/// The shell's plain ringing screen's look (Plenty Core 0.35.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RingLook {
    /// An alarm or a timer: the title, the time big, the line, Snooze and Stop.
    #[default]
    Alarm,
    /// A lost phone being rung (Plenty Connect's "Ring a phone", K10; the redesign's page 39): the title ("Plenty
    /// Connect is ringing this phone"), the finder's line big ("Found it? Ring Alex on 0491 570 006") and one big
    /// Stop ringing, which works without unlocking. Never a Snooze.
    Found,
}

/// How long a lost phone rings before it stops by itself (Plenty Core 0.35.2, K10), in minutes.
pub const FOUND_STOP_AFTER_MIN: u32 = 5;

/// How long a ring waits for the app it handed its sound to before ringing its own sound.
pub const HAND_OVER_WAIT_SECS: u32 = 15;

/// Plenty Music's package, and the actions the Kotlin Plenty Clock used (Plenty Music still answers them).
pub const MUSIC_PACKAGE: &str = "org.plentysoftware.music";
/// Plenty Music's "what can an alarm wake you up to?" picker: start it with [`crate::files::Pick::Family`]; it
/// answers `play` (the choice) and `name` (its title).
pub const MUSIC_PICK: &str = "org.plentysoftware.music.action.PICK_WAKE";
/// Plenty Music's "play now" screen, which finishes straight away (OK when something will play).
pub const MUSIC_PLAY: &str = "org.plentysoftware.music.action.WAKE_PLAY";
/// Plenty Music's "the alarm was snoozed: pause" broadcast.
pub const MUSIC_PAUSE: &str = "org.plentysoftware.music.action.WAKE_PAUSE";
/// How the Kotlin Plenty Clock stored a Plenty Music sound: this, then the choice (`liked`, `mix`, `playlist:<key>`).
pub const MUSIC_PREFIX: &str = "plentymusic:";

/// A ring's sound handed to another Plenty app ([`Ring::hand_over`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandOver {
    /// The other app's package.
    pub package: String,
    /// The action of its screen that starts playing (it gets `play` and `fade_seconds`, and answers OK when
    /// something will play).
    pub action: String,
    /// What to play, in that app's own words (Plenty Music: `liked`, `mix`, `playlist:<key>`).
    pub play: String,
    /// How many seconds it gets louder over.
    pub fade_secs: u32,
    /// The broadcast that tells it the ring was snoozed (empty for none).
    pub pause_action: String,
}

impl Default for HandOver {
    fn default() -> Self {
        HandOver {
            package: MUSIC_PACKAGE.into(),
            action: MUSIC_PLAY.into(),
            play: String::new(),
            fade_secs: 30,
            pause_action: MUSIC_PAUSE.into(),
        }
    }
}

impl HandOver {
    /// Plenty Music plays `play` (its own choice, as its picker answered), louder over `fade_secs`.
    pub fn plenty_music(play: &str, fade_secs: u32) -> HandOver {
        HandOver {
            play: play.trim().into(),
            fade_secs: fade_secs.min(FADE_SECS_MAX),
            ..HandOver::default()
        }
    }

    /// A Kotlin Plenty Clock alarm's sound (`plentymusic:<what>`) as a hand-over to Plenty Music; None for any other
    /// sound (a `content://` address, or empty).
    ///
    /// ```
    /// use plenty_shell::alarm::HandOver;
    /// assert_eq!(HandOver::from_sound("plentymusic:liked", 60).map(|h| h.play), Some("liked".to_string()));
    /// assert!(HandOver::from_sound("content://media/1", 60).is_none());
    /// assert!(HandOver::from_sound("plentymusic:", 60).is_none());
    /// ```
    pub fn from_sound(sound: &str, fade_secs: u32) -> Option<HandOver> {
        let what = sound.trim().strip_prefix(MUSIC_PREFIX)?.trim();
        if what.is_empty() || what.chars().any(char::is_control) {
            return None;
        }
        Some(HandOver::plenty_music(what, fade_secs))
    }

    /// The sound as the Kotlin Plenty Clock stored it, for the app's own settings (`plentymusic:<what>`).
    pub fn to_sound(&self) -> String {
        format!("{MUSIC_PREFIX}{}", self.play)
    }
}

impl Default for Ring {
    fn default() -> Self {
        Ring {
            id: String::new(),
            at: 0,
            title: String::new(),
            text: String::new(),
            snooze: String::new(),
            stop: String::new(),
            sound: String::new(),
            fade_secs: 0,
            fade_from: 1.0,
            vibration: Vibration::none(),
            stop_after_min: 0,
            flip: false,
            shake: false,
            background: 0x37_47_4F,
            accent: 0xFF_C1_07,
            channel: "ringing".into(),
            open: String::new(),
            app_screen: false,
            stop_opens: false,
            hand_over: None,
            look: RingLook::Alarm,
        }
    }
}

fn clip(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(WORDS_MAX)
        .collect()
}

impl Ring {
    /// A ring with this id at this time, the rest as [`Ring::default`] (fill in the words).
    pub fn new(id: &str, at: i64) -> Ring {
        Ring {
            id: id.into(),
            at,
            ..Ring::default()
        }
    }

    /// A lost phone rung now (Plenty Core 0.35.2; K10, the redesign's page 39): full volume straight away on the
    /// alarm stream (so through silent and Do Not Disturb, once the person has allowed the channel to), a steady
    /// buzz, the [`RingLook::Found`] screen over the lock screen with one big Stop (`stop`, "Stop ringing"), which
    /// works without unlocking. It stops by itself after [`FOUND_STOP_AFTER_MIN`] minutes. The words are the app's:
    /// `title` ("Plenty Connect is ringing this phone") and `line` ("Found it? Ring Alex on 0491 570 006").
    pub fn found(id: &str, at: i64, title: &str, line: &str, stop: &str) -> Ring {
        Ring {
            title: title.into(),
            text: line.into(),
            stop: stop.into(),
            fade_secs: 0,
            fade_from: 1.0,
            vibration: Vibration {
                timings: vec![0, 900, 500],
                amplitudes: Vec::new(),
            },
            stop_after_min: FOUND_STOP_AFTER_MIN,
            look: RingLook::Found,
            ..Ring::new(id, at)
        }
    }

    /// The ring as the shell keeps it, or why it can't be kept: an id (up to [`ID_MAX`], no control characters) and a
    /// time are needed; the vibration must play. The rest is made safe: a fade never starts under [`FADE_FROM_MIN`]
    /// and lasts at most [`FADE_SECS_MAX`]; "Stop ringing after" is at most a day; words are cut to [`WORDS_MAX`];
    /// an empty Stop is "Stop", so a ring can always be stopped.
    pub fn checked(&self) -> Result<Ring, String> {
        let mut r = self.clone();
        if r.id.is_empty() || r.id.chars().count() > ID_MAX || r.id.chars().any(char::is_control) {
            return Err("a ring needs a plain id of up to 200 characters".into());
        }
        if r.at <= 0 {
            return Err("a ring needs a time".into());
        }
        r.vibration.check()?;
        r.fade_from = if r.fade_from.is_finite() {
            r.fade_from.clamp(FADE_FROM_MIN, 1.0)
        } else {
            FADE_FROM_MIN
        };
        r.fade_secs = r.fade_secs.min(FADE_SECS_MAX);
        r.stop_after_min = r.stop_after_min.min(STOP_AFTER_MAX);
        r.title = clip(&r.title);
        r.text = clip(&r.text);
        r.snooze = clip(&r.snooze);
        r.stop = clip(&r.stop);
        if r.stop.trim().is_empty() {
            r.stop = "Stop".into();
        }
        if r.look == RingLook::Found {
            // a lost phone is never snoozed
            r.snooze.clear();
        }
        r.background &= 0xFF_FF_FF;
        r.accent &= 0xFF_FF_FF;
        if r.channel.is_empty() {
            r.channel = "ringing".into();
        }
        // a hand-over that can't reach an app rings the ring's own sound
        if let Some(h) = r.hand_over.as_mut() {
            h.fade_secs = h.fade_secs.min(FADE_SECS_MAX);
            h.play = clip(&h.play);
        }
        if r.hand_over
            .as_ref()
            .is_some_and(|h| h.package.trim().is_empty() || h.action.trim().is_empty())
        {
            r.hand_over = None;
        }
        Ok(r)
    }

    /// The ring as JSON, as the shell's Java reads it.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The volume `secs` seconds into the ring (0 to 1 of the alarm volume): from [`Ring::fade_from`] up to full over
    /// [`Ring::fade_secs`], never under [`FADE_FROM_MIN`]. The shell's Java follows the same line.
    pub fn volume_at(&self, secs: f32) -> f32 {
        let from = if self.fade_from.is_finite() {
            self.fade_from.clamp(FADE_FROM_MIN, 1.0)
        } else {
            FADE_FROM_MIN
        };
        if self.fade_secs == 0 || !secs.is_finite() || secs <= 0.0 {
            return if self.fade_secs == 0 { 1.0 } else { from };
        }
        let done = (secs / self.fade_secs.min(FADE_SECS_MAX) as f32).min(1.0);
        (from + (1.0 - from) * done).clamp(FADE_FROM_MIN, 1.0)
    }
}

/// The whole plan: every ring the shell has set.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Plan {
    /// The rings, soonest first.
    #[serde(default)]
    pub rings: Vec<Ring>,
}

impl Plan {
    /// A plan from these rings: each checked (one that can't be kept is an error), one per id (the last wins),
    /// soonest first.
    pub fn of(rings: &[Ring]) -> Result<Plan, String> {
        let mut out: Vec<Ring> = Vec::with_capacity(rings.len());
        for r in rings {
            let r = r.checked()?;
            out.retain(|o| o.id != r.id);
            out.push(r);
        }
        out.sort_by_key(|r| r.at);
        Ok(Plan { rings: out })
    }

    /// The plan in its file. A file that's broken or missing is an empty plan; a ring in it that can't be read is
    /// left out, never a crash (outside input).
    pub fn from_json(text: &str) -> Plan {
        let Ok(serde_json::Value::Object(top)) = serde_json::from_str::<serde_json::Value>(text)
        else {
            return Plan::default();
        };
        let Some(serde_json::Value::Array(list)) = top.get("rings") else {
            return Plan::default();
        };
        let mut rings: Vec<Ring> = list
            .iter()
            .filter_map(|v| serde_json::from_value::<Ring>(v.clone()).ok())
            .filter_map(|r| r.checked().ok())
            .collect();
        rings.sort_by_key(|r| r.at);
        Plan { rings }
    }

    /// The plan as its file holds it.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{\"rings\":[]}".into())
    }

    /// The ring with this id.
    pub fn get(&self, id: &str) -> Option<&Ring> {
        self.rings.iter().find(|r| r.id == id)
    }

    /// The next ring after `now`.
    pub fn next(&self, now: i64) -> Option<&Ring> {
        self.rings
            .iter()
            .filter(|r| r.at > now)
            .min_by_key(|r| r.at)
    }
}

/// The quiet wake-ups' file name, beside [`PLAN_FILE`] (the shell's `PlentyAlarm` reads the same name).
pub const DUE_FILE: &str = "plenty_due.json";

/// A quiet wake-up: nothing rings, the app's `alarm` hook is handed [`Event::Due`] at about this time, also with the
/// app closed (Clock: the upcoming notice, the bedtime reminder, "Are you awake?", fetching the weather early). Set
/// with Android's `setExactAndAllowWhileIdle` (as close as Android allows without exact alarms), kept in
/// device-protected storage and set again after a restart; one up to 5 minutes late still comes, older ones are
/// dropped.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Due {
    /// The app's own id for it (setting the same id again replaces it).
    pub id: String,
    /// When, in milliseconds since 1970 (UTC).
    pub at: i64,
}

impl Due {
    /// A quiet wake-up with this id at this time.
    pub fn new(id: &str, at: i64) -> Due {
        Due { id: id.into(), at }
    }
}

/// Every quiet wake-up as their file holds them: each with a plain id (as a ring's) and a time, one per id (the last
/// wins), soonest first; a bad one is an error.
pub fn due_json(dues: &[Due]) -> Result<String, String> {
    let mut out: Vec<Due> = Vec::with_capacity(dues.len());
    for d in dues {
        if d.id.is_empty() || d.id.chars().count() > ID_MAX || d.id.chars().any(char::is_control) {
            return Err("a wake-up needs a plain id of up to 200 characters".into());
        }
        if d.at <= 0 {
            return Err("a wake-up needs a time".into());
        }
        out.retain(|o| o.id != d.id);
        out.push(d.clone());
    }
    out.sort_by_key(|d| d.at);
    Ok(serde_json::json!({ "due": out }).to_string())
}

/// The quiet wake-ups in their file (broken or missing: none).
pub fn dues_from_json(text: &str) -> Vec<Due> {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v.get("due").cloned())
        .and_then(|v| serde_json::from_value::<Vec<Due>>(v).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|d| !d.id.is_empty() && d.at > 0)
        .collect()
}

/// Why the shell set every ring again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reset {
    /// The phone started and isn't unlocked yet (only device-protected storage can be read).
    LockedBoot,
    /// The phone started (or was unlocked for the first time since it started).
    Boot,
    /// The clock was changed.
    TimeSet,
    /// The time zone changed: rings planned for a time of day need planning again.
    ZoneChanged,
    /// The app was updated.
    Updated,
    /// Exact alarms were allowed or taken away ("Alarms and reminders").
    ExactChanged,
}

/// What the shell hands the app's `alarm` hook. The shell has already done the safe part (the sound is stopped
/// before Stop or Snooze is handed over; a fired ring is already ringing), so the app only decides what comes next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A planned ring went off and is ringing now. Plan the next one.
    Fired {
        /// The ring's id.
        id: String,
    },
    /// After a restart: this ring's time went by while the phone was off. It has been taken out of the plan.
    Missed {
        /// The ring's id.
        id: String,
        /// When it should have rung (ms since 1970).
        at: i64,
    },
    /// The shell set every ring again from the plan (after a restart, a clock or time-zone change, an update).
    Reset {
        /// Why.
        why: Reset,
    },
    /// Snooze was tapped (on the ringing screen or the notification). The ringing has stopped.
    Snooze {
        /// The ring's id.
        id: String,
    },
    /// Stop was tapped. The ringing has stopped.
    Stop {
        /// The ring's id.
        id: String,
    },
    /// "Stop ringing after" ran out: the sound and vibration have stopped; planned rings are untouched.
    TimedOut {
        /// The ring's id.
        id: String,
    },
    /// A volume key was pressed on the ringing screen (the volume isn't changed).
    VolumeKey {
        /// The ring's id.
        id: String,
        /// Volume up (else down).
        up: bool,
    },
    /// The phone was turned face down while ringing (asked for with [`Ring::flip`]).
    Flipped {
        /// The ring's id.
        id: String,
    },
    /// A firm shake while ringing (asked for with [`Ring::shake`]).
    Shaken {
        /// The ring's id.
        id: String,
        /// Shakes so far in this ring.
        count: u32,
    },
    /// Reading aloud ([`crate::speech`]) finished or was stopped.
    SpeechDone,
    /// A quiet wake-up ([`Due`]) came. It has been taken out of the list.
    Due {
        /// Its id.
        id: String,
    },
    /// The beeps ([`crate::beeps`]) came to their end (`stopped`: Stop was tapped on their notification).
    BeepsEnded {
        /// Stop was tapped (else the last beep went).
        stopped: bool,
    },
}

impl Event {
    /// The event from what the shell's Java hands Rust: its kind, an id, and a number (a time, a count, a key). An
    /// unknown kind is nothing.
    pub fn from_java(kind: &str, id: &str, n: i64) -> Option<Event> {
        let id = id.to_string();
        Some(match kind {
            "fired" => Event::Fired { id },
            "missed" => Event::Missed { id, at: n },
            "reset" => Event::Reset {
                why: match id.as_str() {
                    "locked_boot" => Reset::LockedBoot,
                    "boot" => Reset::Boot,
                    "time" => Reset::TimeSet,
                    "zone" => Reset::ZoneChanged,
                    "update" => Reset::Updated,
                    "exact" => Reset::ExactChanged,
                    _ => return None,
                },
            },
            "snooze" => Event::Snooze { id },
            "stop" => Event::Stop { id },
            "timed_out" => Event::TimedOut { id },
            "volume" => Event::VolumeKey { id, up: n == 1 },
            "flip" => Event::Flipped { id },
            "shake" => Event::Shaken {
                id,
                count: u32::try_from(n).unwrap_or(0),
            },
            "spoken" => Event::SpeechDone,
            "due" => Event::Due { id },
            "beeps" => Event::BeepsEnded { stopped: n == 1 },
            _ => return None,
        })
    }
}

/// The app's `alarm` hook when it has no alarms: nothing to do.
pub fn none<T>(_event: &Event, _phone: &T) {}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JClass, JObject, JString, JValue};
    use jni::JNIEnv;

    use super::{Event, Plan, Ring, PLAN_FILE};
    use crate::phone::{class, Phone};

    extern "Rust" {
        /// The app's answer to an alarm event (defined by `app_hooks!`).
        fn plenty_alarm_event(event: &Event, phone: &Phone);
    }

    const ALARM: &str = "org.plentysoftware.shell.PlentyAlarm";

    /// Sets every ring in `rings` and takes away any other the shell had set: the whole plan at once (Clock: after
    /// every change, so the phone always holds the next ring of every alarm).
    pub fn plan(phone: &Phone, rings: &[Ring]) -> Result<(), String> {
        let json = Plan::of(rings)?.to_json();
        phone.with("the alarms couldn't be set", |env, c| {
            let cls = class(env, c, ALARM)?;
            let j = env.new_string(&json)?;
            env.call_static_method(
                &cls,
                "replace",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// Sets every quiet wake-up in `dues` and takes away any other: the whole list at once (see [`super::Due`]).
    pub fn plan_due(phone: &Phone, dues: &[super::Due]) -> Result<(), String> {
        let json = super::due_json(dues)?;
        phone.with("the wake-ups couldn't be set", |env, c| {
            let cls = class(env, c, ALARM)?;
            let j = env.new_string(&json)?;
            env.call_static_method(
                &cls,
                "replaceDue",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// The quiet wake-ups the shell holds.
    pub fn planned_due(phone: &Phone) -> Vec<super::Due> {
        crate::device::read(phone, super::DUE_FILE)
            .and_then(|b| String::from_utf8(b).ok())
            .map(|t| super::dues_from_json(&t))
            .unwrap_or_default()
    }

    /// Sets one ring (replacing any with the same id), keeping the rest.
    pub fn set(phone: &Phone, ring: &Ring) -> Result<(), String> {
        let json = ring.checked()?.to_json();
        phone.with("the alarm couldn't be set", |env, c| {
            let cls = class(env, c, ALARM)?;
            let j = env.new_string(&json)?;
            env.call_static_method(
                &cls,
                "set",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// Takes away the ring with this id (nothing happens if there's none).
    pub fn cancel(phone: &Phone, id: &str) -> Result<(), String> {
        phone.with("the alarm couldn't be taken away", |env, c| {
            let cls = class(env, c, ALARM)?;
            let j = env.new_string(id)?;
            env.call_static_method(
                &cls,
                "cancel",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(c), JValue::Object(&j)],
            )?;
            Ok(())
        })
    }

    /// The plan as the shell holds it (readable before the first unlock).
    pub fn planned(phone: &Phone) -> Plan {
        crate::device::read(phone, PLAN_FILE)
            .and_then(|b| String::from_utf8(b).ok())
            .map(|t| Plan::from_json(&t))
            .unwrap_or_default()
    }

    /// Whether Android lets this app ring on the minute ("Alarms and reminders"; always before Android 12). Without
    /// it the shell still sets each ring, as close to its time as Android allows.
    pub fn exact_allowed(phone: &Phone) -> bool {
        phone
            .with("exact alarms couldn't be checked", |env, c| {
                let cls = class(env, c, ALARM)?;
                env.call_static_method(
                    &cls,
                    "canExact",
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(c)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Opens Android's "Alarms and reminders" page for this app, to allow exact alarms. Needs the app open.
    pub fn open_exact_page(phone: &Phone) -> Result<(), String> {
        crate::files::open_system(phone, "exact_alarms")
    }

    /// When the phone's next alarm clock rings, if it's one of this app's (the time the status bar shows), in ms
    /// since 1970.
    pub fn next_shown(phone: &Phone) -> Option<i64> {
        phone
            .with("the next alarm couldn't be read", |env, c| {
                let cls = class(env, c, ALARM)?;
                env.call_static_method(
                    &cls,
                    "nextShown",
                    "(Landroid/content/Context;)J",
                    &[JValue::Object(c)],
                )?
                .j()
            })
            .ok()
            .filter(|t| *t > 0)
    }

    /// Called by the shell's Java (`PlentyAlarm.event`) for every alarm, ringing and speech event: hands it to the
    /// app.
    // The name Android's JNI looks for. Reviewed (docs/SHELL.md "PlentyAlarm.event"): only reads what JNI hands it,
    // and calls the app's hook, which its stub defines with exactly this signature.
    #[allow(unsafe_code)]
    #[no_mangle]
    pub extern "system" fn Java_org_plentysoftware_shell_PlentyAlarm_event<'a>(
        mut env: JNIEnv<'a>,
        _class: JClass<'a>,
        context: JObject<'a>,
        kind: JString<'a>,
        id: JString<'a>,
        n: i64,
    ) {
        let read = |env: &mut JNIEnv<'a>, s: &JString<'a>| -> String {
            if s.is_null() {
                return String::new();
            }
            env.get_string(s).map(String::from).unwrap_or_default()
        };
        let (kind, id) = (read(&mut env, &kind), read(&mut env, &id));
        let Some(event) = Event::from_java(&kind, &id, n) else {
            return;
        };
        let Ok(phone) = Phone::from_context(&mut env, &context) else {
            return;
        };
        // SAFETY (reviewed): the app's stub defines this function with exactly this signature.
        unsafe { plenty_alarm_event(&event, &phone) };
    }
}

#[cfg(target_os = "android")]
pub use android::{
    cancel, exact_allowed, next_shown, open_exact_page, plan, plan_due, planned, planned_due, set,
};

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_phone_rings_loud_with_one_stop_and_never_a_snooze() {
        let mut r = Ring::found(
            "find-1",
            1_000,
            "Plenty Connect is ringing this phone",
            "Found it? Ring Alex on 0491 570 006",
            "Stop ringing",
        );
        r.snooze = "Snooze".into();
        let c = r.checked().unwrap();
        assert_eq!(c.look, RingLook::Found);
        assert!(c.snooze.is_empty(), "a lost phone is never snoozed");
        assert_eq!(c.stop, "Stop ringing");
        assert_eq!(c.volume_at(0.0), 1.0, "full volume straight away");
        assert_eq!(c.stop_after_min, FOUND_STOP_AFTER_MIN);
        assert!(!c.vibration.is_none());
        let j = c.to_json();
        assert!(j.contains("\"look\":\"found\""), "{j}");
        // an older plan's ring, without a look, is an alarm
        let old: Ring = serde_json::from_str("{\"id\":\"a\",\"at\":5}").unwrap();
        assert_eq!(old.look, RingLook::Alarm);
    }

    #[test]
    fn quiet_wake_ups_keep_one_per_id_soonest_first() {
        let j = due_json(&[Due::new("b", 20), Due::new("a", 30), Due::new("b", 10)]).unwrap();
        let back = dues_from_json(&j);
        assert_eq!(back, vec![Due::new("b", 10), Due::new("a", 30)]);
        assert!(due_json(&[Due::new("", 5)]).is_err());
        assert!(due_json(&[Due::new("x", 0)]).is_err());
        assert!(due_json(&[Due::new("a\nb", 5)]).is_err());
        assert!(dues_from_json("nonsense").is_empty());
        assert!(dues_from_json("{\"due\":[{\"id\":\"\",\"at\":5}]}").is_empty());
    }

    #[test]
    fn due_and_beeps_events_come_from_java() {
        assert_eq!(
            Event::from_java("due", "upcoming:a", 0),
            Some(Event::Due {
                id: "upcoming:a".into()
            })
        );
        assert_eq!(
            Event::from_java("beeps", "", 1),
            Some(Event::BeepsEnded { stopped: true })
        );
        assert_eq!(
            Event::from_java("beeps", "", 0),
            Some(Event::BeepsEnded { stopped: false })
        );
    }

    #[test]
    fn stop_opens_is_kept_in_the_plan() {
        let mut r = Ring::new("a", 5);
        r.app_screen = true;
        r.stop_opens = true;
        let p = Plan::from_json(&Plan::of(&[r]).unwrap().to_json());
        assert!(p.rings[0].stop_opens);
        // an older plan without it reads as false
        let p = Plan::from_json("{\"rings\":[{\"id\":\"a\",\"at\":5}]}");
        assert!(!p.rings[0].stop_opens);
    }

    fn heartbeat() -> Vibration {
        // the Kotlin Clock's heartbeat, as the app would hand it over
        Vibration::new(&[0, 110, 120, 160, 900], &[]).unwrap()
    }

    #[test]
    fn vibrations_are_checked() {
        assert!(Vibration::none().check().is_ok());
        assert!(Vibration::none().is_none());
        assert_eq!(heartbeat().round_ms(), 1290);
        // with strengths (the Kotlin's rising pattern)
        let rising = Vibration::new(
            &[0, 400, 300, 400, 300, 400, 300, 700, 900],
            &[0, 60, 0, 120, 0, 190, 0, 255, 0],
        )
        .unwrap();
        assert_eq!(rising.round_ms(), 3700);
        assert!(
            Vibration::new(&[0, 100], &[0]).is_err(),
            "one strength each"
        );
        assert!(Vibration::new(&[0, 100], &[0, 256]).is_err());
        assert!(Vibration::new(&[0, -1], &[]).is_err());
        assert!(Vibration::new(&[0, 60_001], &[]).is_err());
        assert!(Vibration::new(&[500], &[]).is_err(), "only a pause");
        assert!(Vibration::new(&[0, 0, 0], &[]).is_err());
        assert!(Vibration::new(&[0, 100], &[0, 0]).is_err(), "no strength");
        assert!(Vibration::new(&[1; 65], &[]).is_err());
        let only_strengths = Vibration {
            timings: vec![],
            amplitudes: vec![1],
        };
        assert!(only_strengths.check().is_err());
    }

    #[test]
    fn rings_are_made_safe() {
        let mut r = Ring::new("alarm-1", 1_797_134_700_000);
        r.fade_secs = 60;
        r.fade_from = 0.0;
        r.stop_after_min = 99_999;
        r.title = "Alarm\nnow".into();
        r.vibration = heartbeat();
        r.background = 0xFF11_2233;
        let c = r.checked().unwrap();
        assert_eq!(c.fade_from, FADE_FROM_MIN, "never starts at 0");
        assert_eq!(c.stop_after_min, STOP_AFTER_MAX);
        assert_eq!(c.title, "Alarm now");
        assert_eq!(c.stop, "Stop", "always a way to stop");
        assert_eq!(c.background, 0x11_2233);
        r.fade_from = f32::NAN;
        assert_eq!(r.checked().unwrap().fade_from, FADE_FROM_MIN);
        r.fade_from = 7.0;
        r.fade_secs = 100_000;
        let c = r.checked().unwrap();
        assert_eq!((c.fade_from, c.fade_secs), (1.0, FADE_SECS_MAX));
        assert!(Ring::new("", 5).checked().is_err());
        assert!(Ring::new("a\u{0}b", 5).checked().is_err());
        assert!(Ring::new(&"x".repeat(201), 5).checked().is_err());
        assert!(Ring::new("a", 0).checked().is_err());
        let mut bad = Ring::new("a", 5);
        bad.vibration = Vibration {
            timings: vec![0, 0],
            amplitudes: vec![],
        };
        assert!(bad.checked().is_err());
        assert_eq!(Ring::new("a", 5).checked().unwrap().channel, "ringing");
        let long = Ring {
            text: "é".repeat(400),
            ..Ring::new("a", 5)
        };
        assert_eq!(long.checked().unwrap().text.chars().count(), WORDS_MAX);
    }

    #[test]
    fn a_hand_over_to_plenty_music() {
        let mut r = Ring::new("a", 5);
        r.hand_over = HandOver::from_sound("plentymusic:playlist:k1", 9_000);
        let c = r.checked().unwrap();
        let h = c.hand_over.as_ref().unwrap();
        assert_eq!(h.package, MUSIC_PACKAGE);
        assert_eq!(h.action, MUSIC_PLAY);
        assert_eq!(h.pause_action, MUSIC_PAUSE);
        assert_eq!(h.play, "playlist:k1");
        assert_eq!(h.fade_secs, FADE_SECS_MAX, "a fade is at most ten minutes");
        assert_eq!(h.to_sound(), "plentymusic:playlist:k1");
        // the names the Java reads
        let json = c.to_json();
        for key in [
            "\"hand_over\"",
            "\"package\"",
            "\"action\"",
            "\"play\"",
            "\"fade_secs\"",
            "\"pause_action\"",
        ] {
            assert!(json.contains(key), "{key}");
        }
        // an older plan (no hand_over) still reads, as no hand-over
        let old: Ring = serde_json::from_str("{\"id\":\"a\",\"at\":5}").unwrap();
        assert!(old.hand_over.is_none());
        // a hand-over that names no app is dropped: the ring's own sound plays
        r.hand_over = Some(HandOver {
            package: " ".into(),
            ..HandOver::plenty_music("liked", 30)
        });
        assert!(r.checked().unwrap().hand_over.is_none());
        assert!(HandOver::from_sound("plentymusic:a\nb", 30).is_none());
        assert_eq!(HAND_OVER_WAIT_SECS, 15);
    }

    #[test]
    fn fades_never_start_at_zero() {
        let mut r = Ring::new("a", 5);
        assert_eq!(r.volume_at(0.0), 1.0, "no fade: full straight away");
        r.fade_secs = 60;
        r.fade_from = 0.0;
        assert_eq!(r.volume_at(0.0), FADE_FROM_MIN);
        assert!(r.volume_at(-3.0) >= FADE_FROM_MIN);
        let half = r.volume_at(30.0);
        assert!((half - (0.05 + 0.95 * 0.5)).abs() < 1e-6);
        assert_eq!(r.volume_at(60.0), 1.0);
        assert_eq!(r.volume_at(600.0), 1.0);
        assert_eq!(r.volume_at(f32::NAN), FADE_FROM_MIN);
        // the whole way up only ever rises
        let mut last = 0.0;
        for s in 0..=70 {
            let v = r.volume_at(s as f32);
            assert!(v >= last && v >= FADE_FROM_MIN);
            last = v;
        }
    }

    #[test]
    fn plans_round_trip_as_the_java_reads_them() {
        let mut a = Ring::new("work", 2_000);
        a.title = "Alarm".into();
        a.snooze = "Snooze 10 min".into();
        a.vibration = heartbeat();
        a.fade_secs = 60;
        a.fade_from = 0.1;
        let b = Ring::new("gym", 1_000);
        let again = Ring {
            title: "Second".into(),
            ..Ring::new("work", 3_000)
        };
        let plan = Plan::of(&[a, b, again]).unwrap();
        assert_eq!(plan.rings.len(), 2, "one per id, the last wins");
        assert_eq!(plan.rings[0].id, "gym", "soonest first");
        assert_eq!(plan.get("work").unwrap().title, "Second");
        let json = plan.to_json();
        // the names the Java reads
        for key in [
            "\"rings\"",
            "\"id\"",
            "\"at\"",
            "\"title\"",
            "\"text\"",
            "\"snooze\"",
            "\"stop\"",
            "\"sound\"",
            "\"fade_secs\"",
            "\"fade_from\"",
            "\"vibration\"",
            "\"timings\"",
            "\"stop_after_min\"",
            "\"flip\"",
            "\"shake\"",
            "\"background\"",
            "\"accent\"",
            "\"channel\"",
            "\"open\"",
            "\"app_screen\"",
        ] {
            assert!(json.contains(key), "{key} missing");
        }
        assert_eq!(Plan::from_json(&json), plan);
        assert_eq!(plan.next(1_500).unwrap().id, "work");
        assert_eq!(plan.next(1_000).unwrap().id, "work");
        assert!(plan.next(3_000).is_none());
        assert!(Plan::of(&[Ring::new("", 1)]).is_err());
    }

    #[test]
    fn a_broken_plan_is_never_a_crash() {
        assert_eq!(Plan::from_json(""), Plan::default());
        assert_eq!(Plan::from_json("[1,2]"), Plan::default());
        assert_eq!(Plan::from_json("{\"rings\":7}"), Plan::default());
        // a broken ring is left out, the good one kept; missing fields take their defaults
        let p = Plan::from_json(
            "{\"rings\":[{\"id\":\"ok\",\"at\":5},{\"id\":\"\",\"at\":5},{\"at\":\"x\"},3,{\"id\":\"v\",\"at\":9,\"vibration\":{\"timings\":[0,0]}}]}",
        );
        assert_eq!(p.rings.len(), 1);
        assert_eq!(p.rings[0].id, "ok");
        assert_eq!(p.rings[0].fade_from, 1.0);
        assert_eq!(p.rings[0].stop, "Stop");
    }

    #[test]
    fn events_from_the_java() {
        assert_eq!(
            Event::from_java("fired", "a", 0),
            Some(Event::Fired { id: "a".into() })
        );
        assert_eq!(
            Event::from_java("missed", "a", 77),
            Some(Event::Missed {
                id: "a".into(),
                at: 77
            })
        );
        for (word, why) in [
            ("locked_boot", Reset::LockedBoot),
            ("boot", Reset::Boot),
            ("time", Reset::TimeSet),
            ("zone", Reset::ZoneChanged),
            ("update", Reset::Updated),
            ("exact", Reset::ExactChanged),
        ] {
            assert_eq!(
                Event::from_java("reset", word, 0),
                Some(Event::Reset { why })
            );
        }
        assert_eq!(Event::from_java("reset", "other", 0), None);
        assert_eq!(
            Event::from_java("volume", "a", 1),
            Some(Event::VolumeKey {
                id: "a".into(),
                up: true
            })
        );
        assert_eq!(
            Event::from_java("volume", "a", 0),
            Some(Event::VolumeKey {
                id: "a".into(),
                up: false
            })
        );
        assert_eq!(
            Event::from_java("shake", "a", 3),
            Some(Event::Shaken {
                id: "a".into(),
                count: 3
            })
        );
        assert_eq!(
            Event::from_java("shake", "a", -3),
            Some(Event::Shaken {
                id: "a".into(),
                count: 0
            })
        );
        assert_eq!(
            Event::from_java("snooze", "a", 0),
            Some(Event::Snooze { id: "a".into() })
        );
        assert_eq!(
            Event::from_java("stop", "a", 0),
            Some(Event::Stop { id: "a".into() })
        );
        assert_eq!(
            Event::from_java("timed_out", "a", 0),
            Some(Event::TimedOut { id: "a".into() })
        );
        assert_eq!(
            Event::from_java("flip", "a", 0),
            Some(Event::Flipped { id: "a".into() })
        );
        assert_eq!(Event::from_java("spoken", "", 0), Some(Event::SpeechDone));
        assert_eq!(Event::from_java("nonsense", "a", 0), None);
        none(&Event::SpeechDone, &());
    }
}
