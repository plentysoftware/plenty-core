//! Trimming (keep only a part) or cutting (take a part out) as the sound streams through: the frames from `from` to
//! `to` stay or go. Times are frames at the file's own rate; the app turns milliseconds into frames.

/// The trim or cut.
pub struct Edit {
    channels: usize,
    from: u64,
    to: u64,
    keep: bool,
    at: u64,
}

impl Edit {
    /// Keeps (`keep`) or cuts out frames `from` to `to` (not including `to`).
    pub fn new(channels: usize, from: u64, to: u64, keep: bool) -> Edit {
        Edit {
            channels: channels.max(1),
            from: from.min(to),
            to: to.max(from),
            keep,
            at: 0,
        }
    }

    /// The frames that stay of the next piece.
    pub fn push(&mut self, pcm: &[i16]) -> Vec<i16> {
        let frames = (pcm.len() / self.channels) as u64;
        let start = self.at;
        self.at += frames;
        // the part of this piece inside from..to, as frames within the piece
        let a = self.from.clamp(start, self.at) - start;
        let b = self.to.clamp(start, self.at) - start;
        let ch = self.channels;
        let slice = |x: u64, y: u64| {
            pcm.get(x as usize * ch..y as usize * ch)
                .unwrap_or(&[])
                .to_vec()
        };
        if self.keep {
            slice(a, b)
        } else {
            let mut v = slice(0, a);
            v.extend(slice(b, frames));
            v
        }
    }

    /// Frames that will be left after the whole file (`total` frames long).
    pub fn left(&self, total: u64) -> u64 {
        let inside = self.to.min(total).saturating_sub(self.from.min(total));
        if self.keep {
            inside
        } else {
            total - inside
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_and_cut_across_pieces() {
        let src: Vec<i16> = (0..2000).map(|i| (i / 2) as i16).collect(); // stereo, frame n holds n
        let run = |keep: bool| {
            let mut e = Edit::new(2, 300, 700, keep);
            src.chunks(256)
                .flat_map(|p| e.push(p))
                .collect::<Vec<i16>>()
        };
        let kept = run(true);
        assert_eq!(kept.len(), 800);
        assert_eq!((kept[0], kept[799]), (300, 699));
        let cut = run(false);
        assert_eq!(cut.len(), 1200);
        assert_eq!((cut[599], cut[600]), (299, 700));
        assert_eq!(Edit::new(2, 300, 700, true).left(1000), 400);
        assert_eq!(Edit::new(2, 300, 1700, false).left(1000), 300);
        assert_eq!(
            Edit::new(1, 700, 300, true).left(1000),
            400,
            "ends either way round"
        );
    }
}
