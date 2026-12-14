//! Pictures played back on a timeline (`ZoomPicture` with `Timeline`; Plenty Core branch `weather-core`, Weather's
//! radar, handover §5.6 and §12 item 3): which frame shows, Play and Pause, the handle moved by hand, and a longer
//! hold on the newest so it can be read. The app's timer asks [`Playback::delay`] and calls [`Playback::step`].
//!
//! ```
//! use plenty_ui::frames::Playback;
//! let mut p = Playback::new(3);
//! assert_eq!(p.at, 2, "starts on the newest");
//! p.play();
//! assert_eq!(p.at, 0, "playing from the newest starts again from the oldest");
//! p.step();
//! p.step();
//! assert_eq!((p.at, p.delay().as_millis()), (2, 1500));
//! p.step();
//! assert_eq!(p.at, 0);
//! ```

use std::time::Duration;

use crate::words::{fill, word};

/// How long each frame shows while playing.
pub const FRAME: Duration = Duration::from_millis(500);
/// How long the newest holds before starting again.
pub const NEWEST: Duration = Duration::from_millis(1500);

/// The playback of a run of frames, oldest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Playback {
    /// How many frames.
    pub count: usize,
    /// The one showing.
    pub at: usize,
    /// Whether it's playing.
    pub playing: bool,
}

impl Playback {
    /// `count` frames, showing the newest, paused.
    pub fn new(count: usize) -> Playback {
        Playback {
            count,
            at: count.saturating_sub(1),
            playing: false,
        }
    }

    /// The frames changed (more arrived, newest first while loading): keeps showing the newest when it was, else the
    /// same frame where it still exists.
    pub fn resize(&mut self, count: usize) {
        let was_newest = self.at + 1 >= self.count;
        self.count = count;
        if was_newest || self.at >= count {
            self.at = count.saturating_sub(1);
        }
        if count < 2 {
            self.playing = false;
        }
    }

    /// Plays (from the oldest when on the newest).
    pub fn play(&mut self) {
        if self.count < 2 {
            return;
        }
        if self.at + 1 >= self.count {
            self.at = 0;
        }
        self.playing = true;
    }

    /// Pauses where it is.
    pub fn pause(&mut self) {
        self.playing = false;
    }

    /// Play or Pause, whichever it isn't.
    pub fn toggle(&mut self) {
        if self.playing {
            self.pause()
        } else {
            self.play()
        }
    }

    /// The handle moved by hand: shows that frame and pauses.
    pub fn seek(&mut self, at: usize) {
        self.at = at.min(self.count.saturating_sub(1));
        self.playing = false;
    }

    /// The next frame, round to the oldest after the newest.
    pub fn step(&mut self) {
        if self.count > 0 {
            self.at = (self.at + 1) % self.count;
        }
    }

    /// How long the frame showing stays before the next.
    pub fn delay(&self) -> Duration {
        if self.at + 1 >= self.count {
            NEWEST
        } else {
            FRAME
        }
    }

    /// The button's words: "Play" or "Pause".
    pub fn button(&self) -> &'static str {
        word(if self.playing {
            "plenty_core_pause"
        } else {
            "plenty_core_play"
        })
    }
}

/// While the frames arrive: "Getting the pictures: 3 of 15" style words, filled from the app's own word with two
/// blanks (got, of).
pub fn loading(app_word_with_blanks: &str, got: usize, of: usize) -> String {
    app_word_with_blanks
        .replacen("%1$s", &got.to_string(), 1)
        .replacen("%2$s", &of.to_string(), 1)
}

/// The timeline as heard: "Picture 3 of 15, 2:45 pm".
pub fn spoken(p: &Playback, time: &str) -> String {
    fill(
        "plenty_core_frame_of",
        &[&(p.at + 1).to_string(), &p.count.to_string(), time],
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn little_runs_and_seeking() {
        let mut p = Playback::new(0);
        p.play();
        p.step();
        assert!(!p.playing);
        assert_eq!(p.at, 0);
        let mut p = Playback::new(1);
        p.play();
        assert!(!p.playing, "one frame doesn't play");
        let mut p = Playback::new(5);
        p.play();
        p.seek(99);
        assert_eq!((p.at, p.playing), (4, false));
        p.resize(8);
        assert_eq!(p.at, 7, "keeps to the newest as more arrive");
        p.seek(2);
        p.resize(8);
        assert_eq!(p.at, 2);
        p.resize(2);
        assert_eq!(p.at, 1);
        assert_eq!(p.button(), "Play");
        p.toggle();
        assert_eq!(p.button(), "Pause");
        assert_eq!(spoken(&p, "2:45 pm"), "Picture 1 of 2, 2:45 pm");
        assert_eq!(
            loading("Getting the radar pictures: %1$s of %2$s", 3, 15),
            "Getting the radar pictures: 3 of 15"
        );
    }
}
