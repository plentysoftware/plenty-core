//! The Plenty icons by name, as SVG (`ui/icons/`): the Kotlin apps' own row icons (converted by `tools/icons/convert.py`
//! from the Kotlin's, never edited by hand), plenty-ui's own (back, chevron, more; Send feedback as an outline like the
//! rest; a paintbrush for Make it yours, a ruler for Format; a
//! one-colour Plenty Connect logo, tinted like the rest so it follows the person's colours). An app turns one
//! into its toolkit's picture; plenty-ui colours them in the accent.
//!
//! ```
//! assert!(plenty_ui::icons::svg("sync").is_some());
//! assert!(plenty_ui::icons::svg("no-such-icon").is_none());
//! ```

const ICONS: &[(&str, &[u8])] = &[
    // Plenty News (handover §8.10, §12.1 #1, branch news-core): the 48 thing icons for ThingLook
    (
        "thing-folder",
        include_bytes!("../ui/icons/thing-folder.svg"),
    ),
    (
        "thing-newspaper",
        include_bytes!("../ui/icons/thing-newspaper.svg"),
    ),
    ("thing-globe", include_bytes!("../ui/icons/thing-globe.svg")),
    ("thing-flag", include_bytes!("../ui/icons/thing-flag.svg")),
    (
        "thing-landmark",
        include_bytes!("../ui/icons/thing-landmark.svg"),
    ),
    ("thing-pin", include_bytes!("../ui/icons/thing-pin.svg")),
    ("thing-storm", include_bytes!("../ui/icons/thing-storm.svg")),
    ("thing-sun", include_bytes!("../ui/icons/thing-sun.svg")),
    ("thing-flame", include_bytes!("../ui/icons/thing-flame.svg")),
    (
        "thing-shield",
        include_bytes!("../ui/icons/thing-shield.svg"),
    ),
    ("thing-lock", include_bytes!("../ui/icons/thing-lock.svg")),
    ("thing-code", include_bytes!("../ui/icons/thing-code.svg")),
    (
        "thing-terminal",
        include_bytes!("../ui/icons/thing-terminal.svg"),
    ),
    (
        "thing-server",
        include_bytes!("../ui/icons/thing-server.svg"),
    ),
    ("thing-chip", include_bytes!("../ui/icons/thing-chip.svg")),
    ("thing-phone", include_bytes!("../ui/icons/thing-phone.svg")),
    ("thing-home", include_bytes!("../ui/icons/thing-home.svg")),
    ("thing-bolt", include_bytes!("../ui/icons/thing-bolt.svg")),
    (
        "thing-rocket",
        include_bytes!("../ui/icons/thing-rocket.svg"),
    ),
    ("thing-flask", include_bytes!("../ui/icons/thing-flask.svg")),
    ("thing-bulb", include_bytes!("../ui/icons/thing-bulb.svg")),
    ("thing-cap", include_bytes!("../ui/icons/thing-cap.svg")),
    ("thing-book", include_bytes!("../ui/icons/thing-book.svg")),
    (
        "thing-briefcase",
        include_bytes!("../ui/icons/thing-briefcase.svg"),
    ),
    ("thing-chart", include_bytes!("../ui/icons/thing-chart.svg")),
    ("thing-coin", include_bytes!("../ui/icons/thing-coin.svg")),
    ("thing-bag", include_bytes!("../ui/icons/thing-bag.svg")),
    ("thing-car", include_bytes!("../ui/icons/thing-car.svg")),
    ("thing-send", include_bytes!("../ui/icons/thing-send.svg")),
    (
        "thing-mountain",
        include_bytes!("../ui/icons/thing-mountain.svg"),
    ),
    ("thing-leaf", include_bytes!("../ui/icons/thing-leaf.svg")),
    ("thing-paw", include_bytes!("../ui/icons/thing-paw.svg")),
    ("thing-pram", include_bytes!("../ui/icons/thing-pram.svg")),
    ("thing-pulse", include_bytes!("../ui/icons/thing-pulse.svg")),
    (
        "thing-utensils",
        include_bytes!("../ui/icons/thing-utensils.svg"),
    ),
    (
        "thing-coffee",
        include_bytes!("../ui/icons/thing-coffee.svg"),
    ),
    (
        "thing-trophy",
        include_bytes!("../ui/icons/thing-trophy.svg"),
    ),
    ("thing-game", include_bytes!("../ui/icons/thing-game.svg")),
    ("thing-music", include_bytes!("../ui/icons/thing-music.svg")),
    ("thing-mic", include_bytes!("../ui/icons/thing-mic.svg")),
    ("thing-video", include_bytes!("../ui/icons/thing-video.svg")),
    ("thing-tv", include_bytes!("../ui/icons/thing-tv.svg")),
    (
        "thing-camera",
        include_bytes!("../ui/icons/thing-camera.svg"),
    ),
    (
        "thing-palette",
        include_bytes!("../ui/icons/thing-palette.svg"),
    ),
    (
        "thing-people",
        include_bytes!("../ui/icons/thing-people.svg"),
    ),
    ("thing-heart", include_bytes!("../ui/icons/thing-heart.svg")),
    ("thing-star", include_bytes!("../ui/icons/thing-star.svg")),
    ("thing-feed", include_bytes!("../ui/icons/thing-feed.svg")),
    ("about", include_bytes!("../ui/icons/about.svg")),
    ("account", include_bytes!("../ui/icons/account.svg")),
    (
        "accessibility",
        include_bytes!("../ui/icons/accessibility.svg"),
    ),
    ("add-page", include_bytes!("../ui/icons/add-page.svg")),
    ("again", include_bytes!("../ui/icons/again.svg")),
    ("archive", include_bytes!("../ui/icons/archive.svg")),
    ("back", include_bytes!("../ui/icons/back.svg")),
    ("backspace", include_bytes!("../ui/icons/backspace.svg")),
    ("backup", include_bytes!("../ui/icons/backup.svg")),
    ("bell", include_bytes!("../ui/icons/bell.svg")),
    ("bin", include_bytes!("../ui/icons/bin.svg")),
    ("block", include_bytes!("../ui/icons/block.svg")),
    ("calendar", include_bytes!("../ui/icons/calendar.svg")),
    ("call", include_bytes!("../ui/icons/call.svg")),
    ("camera", include_bytes!("../ui/icons/camera.svg")),
    // Plenty Code Scanner's scan icon, shared with Camera's Scan (branch codes-core)
    ("code-scan", include_bytes!("../ui/icons/code-scan.svg")),
    ("change", include_bytes!("../ui/icons/change.svg")),
    ("check", include_bytes!("../ui/icons/check.svg")),
    ("checklist", include_bytes!("../ui/icons/checklist.svg")),
    ("chevron", include_bytes!("../ui/icons/chevron.svg")),
    (
        "chevron-back",
        include_bytes!("../ui/icons/chevron-back.svg"),
    ),
    ("clock", include_bytes!("../ui/icons/clock.svg")),
    ("close", include_bytes!("../ui/icons/close.svg")),
    ("copy", include_bytes!("../ui/icons/copy.svg")),
    ("data", include_bytes!("../ui/icons/data.svg")),
    ("feedback", include_bytes!("../ui/icons/feedback.svg")),
    ("file", include_bytes!("../ui/icons/file.svg")),
    ("filter", include_bytes!("../ui/icons/filter.svg")),
    (
        "flash-always",
        include_bytes!("../ui/icons/flash-always.svg"),
    ),
    ("flash-auto", include_bytes!("../ui/icons/flash-auto.svg")),
    ("flash-off", include_bytes!("../ui/icons/flash-off.svg")),
    ("flash-photo", include_bytes!("../ui/icons/flash-photo.svg")),
    ("format", include_bytes!("../ui/icons/format.svg")),
    (
        "format-attach",
        include_bytes!("../ui/icons/format-attach.svg"),
    ),
    ("format-bold", include_bytes!("../ui/icons/format-bold.svg")),
    (
        "format-bullet-list",
        include_bytes!("../ui/icons/format-bullet-list.svg"),
    ),
    (
        "format-checkbox",
        include_bytes!("../ui/icons/format-checkbox.svg"),
    ),
    ("format-code", include_bytes!("../ui/icons/format-code.svg")),
    (
        "format-dividing-line",
        include_bytes!("../ui/icons/format-dividing-line.svg"),
    ),
    (
        "format-heading",
        include_bytes!("../ui/icons/format-heading.svg"),
    ),
    (
        "format-italic",
        include_bytes!("../ui/icons/format-italic.svg"),
    ),
    ("format-link", include_bytes!("../ui/icons/format-link.svg")),
    (
        "format-numbered-list",
        include_bytes!("../ui/icons/format-numbered-list.svg"),
    ),
    (
        "format-quote",
        include_bytes!("../ui/icons/format-quote.svg"),
    ),
    (
        "format-strikethrough",
        include_bytes!("../ui/icons/format-strikethrough.svg"),
    ),
    (
        "format-table",
        include_bytes!("../ui/icons/format-table.svg"),
    ),
    ("goal", include_bytes!("../ui/icons/goal.svg")),
    ("gear", include_bytes!("../ui/icons/gear.svg")),
    ("globe", include_bytes!("../ui/icons/globe.svg")),
    ("help", include_bytes!("../ui/icons/help.svg")),
    ("home", include_bytes!("../ui/icons/home.svg")),
    ("import", include_bytes!("../ui/icons/import.svg")),
    ("export", include_bytes!("../ui/icons/export.svg")),
    ("info", include_bytes!("../ui/icons/info.svg")),
    ("key", include_bytes!("../ui/icons/key.svg")),
    ("language", include_bytes!("../ui/icons/language.svg")),
    ("lock", include_bytes!("../ui/icons/lock.svg")),
    ("message", include_bytes!("../ui/icons/message.svg")),
    ("minus", include_bytes!("../ui/icons/minus.svg")),
    ("more", include_bytes!("../ui/icons/more.svg")),
    (
        "open-elsewhere",
        include_bytes!("../ui/icons/open-elsewhere.svg"),
    ),
    ("palette", include_bytes!("../ui/icons/palette.svg")),
    ("pause", include_bytes!("../ui/icons/pause.svg")),
    ("person", include_bytes!("../ui/icons/person.svg")),
    ("pin", include_bytes!("../ui/icons/pin.svg")),
    ("pin-filled", include_bytes!("../ui/icons/pin-filled.svg")),
    ("place", include_bytes!("../ui/icons/place.svg")),
    ("play", include_bytes!("../ui/icons/play.svg")),
    (
        "plenty-connect",
        include_bytes!("../ui/icons/plenty-connect.svg"),
    ),
    (
        "plenty-software",
        include_bytes!("../ui/icons/plenty-software.svg"),
    ),
    ("plus", include_bytes!("../ui/icons/plus.svg")),
    ("scan", include_bytes!("../ui/icons/scan.svg")),
    ("search", include_bytes!("../ui/icons/search.svg")),
    ("send", include_bytes!("../ui/icons/send.svg")),
    ("share", include_bytes!("../ui/icons/share.svg")),
    ("shield", include_bytes!("../ui/icons/shield.svg")),
    ("sort", include_bytes!("../ui/icons/sort.svg")),
    ("sync", include_bytes!("../ui/icons/sync.svg")),
    ("turn", include_bytes!("../ui/icons/turn.svg")),
    ("whole", include_bytes!("../ui/icons/whole.svg")),
    ("stop", include_bytes!("../ui/icons/stop.svg")),
    ("edit", include_bytes!("../ui/icons/edit.svg")),
    (
        "heart-filled",
        include_bytes!("../ui/icons/heart-filled.svg"),
    ),
    ("heart", include_bytes!("../ui/icons/heart.svg")),
    ("link", include_bytes!("../ui/icons/link.svg")),
    ("timer", include_bytes!("../ui/icons/timer.svg")),
    ("next", include_bytes!("../ui/icons/next.svg")),
    ("previous", include_bytes!("../ui/icons/previous.svg")),
    ("shuffle", include_bytes!("../ui/icons/shuffle.svg")),
    ("repeat", include_bytes!("../ui/icons/repeat.svg")),
    ("repeat-one", include_bytes!("../ui/icons/repeat-one.svg")),
    ("queue", include_bytes!("../ui/icons/queue.svg")),
    ("lyrics", include_bytes!("../ui/icons/lyrics.svg")),
    ("mail", include_bytes!("../ui/icons/mail.svg")),
    ("speaker", include_bytes!("../ui/icons/speaker.svg")),
    // where a call's sound goes (Plenty Core 0.34.1; Talk 0.24.0's sound chooser, DB-01): the speaker above is the
    // loudspeaker Declan approved (it was a screen), then the earpiece, Bluetooth and a wired headset; and Photos (the
    // + menu in a conversation, DB-06)
    ("earpiece", include_bytes!("../ui/icons/earpiece.svg")),
    ("bluetooth", include_bytes!("../ui/icons/bluetooth.svg")),
    ("headset", include_bytes!("../ui/icons/headset.svg")),
    ("photos", include_bytes!("../ui/icons/photos.svg")),
    ("up", include_bytes!("../ui/icons/up.svg")),
    ("down", include_bytes!("../ui/icons/down.svg")),
    ("download", include_bytes!("../ui/icons/download.svg")),
    ("downloaded", include_bytes!("../ui/icons/downloaded.svg")),
    ("offline", include_bytes!("../ui/icons/offline.svg")),
    ("plan", include_bytes!("../ui/icons/plan.svg")),
    ("book", include_bytes!("../ui/icons/book.svg")),
    ("history", include_bytes!("../ui/icons/history.svg")),
    ("basket", include_bytes!("../ui/icons/basket.svg")),
    ("recipes", include_bytes!("../ui/icons/recipes.svg")),
    ("back-10", include_bytes!("../ui/icons/back-10.svg")),
    ("flag", include_bytes!("../ui/icons/flag.svg")),
    ("forward-10", include_bytes!("../ui/icons/forward-10.svg")),
    ("lines", include_bytes!("../ui/icons/lines.svg")),
    ("list", include_bytes!("../ui/icons/list.svg")),
    ("mic", include_bytes!("../ui/icons/mic.svg")),
    ("star", include_bytes!("../ui/icons/star.svg")),
    ("star-filled", include_bytes!("../ui/icons/star-filled.svg")),
    ("voicemail", include_bytes!("../ui/icons/voicemail.svg")),
    ("dialpad", include_bytes!("../ui/icons/dialpad.svg")),
    ("add-call", include_bytes!("../ui/icons/add-call.svg")),
    ("merge", include_bytes!("../ui/icons/merge.svg")),
    ("swap", include_bytes!("../ui/icons/swap.svg")),
    ("hold", include_bytes!("../ui/icons/hold.svg")),
    ("mute", include_bytes!("../ui/icons/mute.svg")),
    ("end-call", include_bytes!("../ui/icons/end-call.svg")),
    ("note", include_bytes!("../ui/icons/note.svg")),
    ("scam", include_bytes!("../ui/icons/scam.svg")),
    (
        "archive-outline",
        include_bytes!("../ui/icons/archive-outline.svg"),
    ),
    // Plenty Bookmarks (handover §12.1 items 7 and 8, branch bookmarks-core): its own icons and the folder icons
    ("inbox", include_bytes!("../ui/icons/inbox.svg")),
    ("layers", include_bytes!("../ui/icons/layers.svg")),
    ("rss", include_bytes!("../ui/icons/rss.svg")),
    ("rules", include_bytes!("../ui/icons/rules.svg")),
    ("tabs", include_bytes!("../ui/icons/tabs.svg")),
    ("tidy", include_bytes!("../ui/icons/tidy.svg")),
    ("type", include_bytes!("../ui/icons/type.svg")),
    ("folder", include_bytes!("../ui/icons/folder.svg")),
    ("tag", include_bytes!("../ui/icons/tag.svg")),
    ("people", include_bytes!("../ui/icons/people.svg")),
    ("page", include_bytes!("../ui/icons/page.svg")),
    (
        "check-circle",
        include_bytes!("../ui/icons/check-circle.svg"),
    ),
    ("food", include_bytes!("../ui/icons/food.svg")),
    ("baby", include_bytes!("../ui/icons/baby.svg")),
    ("car", include_bytes!("../ui/icons/car.svg")),
    ("money", include_bytes!("../ui/icons/money.svg")),
    ("work", include_bytes!("../ui/icons/work.svg")),
    ("travel", include_bytes!("../ui/icons/travel.svg")),
    ("game", include_bytes!("../ui/icons/game.svg")),
    ("music", include_bytes!("../ui/icons/music.svg")),
    ("film", include_bytes!("../ui/icons/film.svg")),
    ("shopping", include_bytes!("../ui/icons/shopping.svg")),
    ("tools", include_bytes!("../ui/icons/tools.svg")),
    // Plenty Core 0.34.8, the new look (the redesign's 31 new icons and 8 more; the look audit, row 44)
    ("apps", include_bytes!("../ui/icons/apps.svg")),
    (
        "calendar-time",
        include_bytes!("../ui/icons/calendar-time.svg"),
    ),
    ("charging", include_bytes!("../ui/icons/charging.svg")),
    ("child", include_bytes!("../ui/icons/child.svg")),
    ("consent", include_bytes!("../ui/icons/consent.svg")),
    ("copy-to", include_bytes!("../ui/icons/copy-to.svg")),
    ("device", include_bytes!("../ui/icons/device.svg")),
    ("email", include_bytes!("../ui/icons/email.svg")),
    ("eye", include_bytes!("../ui/icons/eye.svg")),
    ("eye-log", include_bytes!("../ui/icons/eye-log.svg")),
    ("eye-off", include_bytes!("../ui/icons/eye-off.svg")),
    ("family", include_bytes!("../ui/icons/family.svg")),
    ("gift", include_bytes!("../ui/icons/gift.svg")),
    ("guide", include_bytes!("../ui/icons/guide.svg")),
    ("hourglass", include_bytes!("../ui/icons/hourglass.svg")),
    (
        "incoming-call",
        include_bytes!("../ui/icons/incoming-call.svg"),
    ),
    ("map", include_bytes!("../ui/icons/map.svg")),
    ("missed-call", include_bytes!("../ui/icons/missed-call.svg")),
    ("mobile-data", include_bytes!("../ui/icons/mobile-data.svg")),
    ("motion", include_bytes!("../ui/icons/motion.svg")),
    (
        "outgoing-call",
        include_bytes!("../ui/icons/outgoing-call.svg"),
    ),
    ("qr-code", include_bytes!("../ui/icons/qr-code.svg")),
    ("reset", include_bytes!("../ui/icons/reset.svg")),
    ("restore", include_bytes!("../ui/icons/restore.svg")),
    ("screenshot", include_bytes!("../ui/icons/screenshot.svg")),
    ("shortcut", include_bytes!("../ui/icons/shortcut.svg")),
    ("simple", include_bytes!("../ui/icons/simple.svg")),
    ("smile", include_bytes!("../ui/icons/smile.svg")),
    ("sos", include_bytes!("../ui/icons/sos.svg")),
    ("sparkle", include_bytes!("../ui/icons/sparkle.svg")),
    ("text-size", include_bytes!("../ui/icons/text-size.svg")),
    ("tile", include_bytes!("../ui/icons/tile.svg")),
    ("touch", include_bytes!("../ui/icons/touch.svg")),
    ("undo", include_bytes!("../ui/icons/undo.svg")),
    ("upload", include_bytes!("../ui/icons/upload.svg")),
    ("warning", include_bytes!("../ui/icons/warning.svg")),
    ("wifi", include_bytes!("../ui/icons/wifi.svg")),
];

/// Icons drawn in their own colours on a Settings row, not tinted in the accent: the Plenty Software logo (0.11.1).
pub const OWN_COLOURS: [&str; 1] = ["plenty-software"];

/// An icon's SVG by its name (`sync`, `bell`), or None.
pub fn svg(name: &str) -> Option<&'static [u8]> {
    ICONS.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

/// Every icon's name.
pub fn names() -> impl Iterator<Item = &'static str> {
    ICONS.iter().map(|(n, _)| *n)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    #[test]
    fn the_row_icons_are_still_the_kotlins() {
        // run the converter's check when the plenty-apps clone is beside this repo (as on Declan's computer)
        let apps = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plenty-apps");
        if !apps.exists() {
            return;
        }
        let out = std::process::Command::new("python3")
            .args([
                "-I",
                "../../tools/icons/convert.py",
                apps.to_str().unwrap(),
                "ui/icons",
                "--check",
            ])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
    }
}

/// Every icon sits inside its box with room round it, and in its middle (Plenty Core 0.34.0, plan 2.9; Declan: "the
/// Share icon looks odd", "several icons aren't centred; check them all"). Read without an SVG library: the icons use
/// only `path`, `circle` and `rect`, in `g` groups, with no transforms; curves and arcs are followed point by point.
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod fit {
    /// Icons meant to reach their box's edge, each with its reason.
    const ALLOWED: &[(&str, &str)] = &[
        (
            "plenty-software",
            "the logo in its own colours fills its own box; Icon and Row draw it at 30px",
        ),
        (
            "thing-storm",
            "a cloud as wide as the box over its lightning; a tenth of a pixel past the margin, centred",
        ),
    ];

    fn attr(tag: &str, name: &str) -> Option<String> {
        let key = format!(" {name}=\"");
        let at = tag.find(&key)? + key.len();
        let rest = &tag[at..];
        Some(rest[..rest.find('"')?].to_string())
    }

    fn num(s: &str) -> f64 {
        s.trim().parse().unwrap_or(0.0)
    }

    // the path's numbers and command letters, in order
    fn tokens(d: &str) -> Vec<String> {
        let mut out = Vec::new();
        let chars: Vec<char> = d.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
                out.push(c.to_string());
                i += 1;
            } else if c.is_ascii_digit() || c == '-' || c == '+' || c == '.' {
                let mut s = String::new();
                let mut dot = false;
                if c == '-' || c == '+' {
                    s.push(c);
                    i += 1;
                }
                while i < chars.len() {
                    let d = chars[i];
                    if d.is_ascii_digit() {
                        s.push(d);
                    } else if d == '.' && !dot {
                        dot = true;
                        s.push(d);
                    } else if (d == 'e' || d == 'E') && !s.is_empty() {
                        s.push(d);
                        if i + 1 < chars.len() && (chars[i + 1] == '-' || chars[i + 1] == '+') {
                            i += 1;
                            s.push(chars[i]);
                        }
                    } else {
                        break;
                    }
                    i += 1;
                }
                out.push(s);
            } else {
                i += 1;
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn arc(
        (x1, y1): (f64, f64),
        rx: f64,
        ry: f64,
        phi: f64,
        large: bool,
        sweep: bool,
        (x2, y2): (f64, f64),
        pts: &mut Vec<(f64, f64)>,
    ) {
        let (mut rx, mut ry) = (rx.abs(), ry.abs());
        if rx == 0.0 || ry == 0.0 {
            pts.push((x2, y2));
            return;
        }
        let p = phi.to_radians();
        let (c, s) = (p.cos(), p.sin());
        let (dx, dy) = ((x1 - x2) / 2.0, (y1 - y2) / 2.0);
        let (xp, yp) = (c * dx + s * dy, -s * dx + c * dy);
        let lam = xp * xp / (rx * rx) + yp * yp / (ry * ry);
        if lam > 1.0 {
            rx *= lam.sqrt();
            ry *= lam.sqrt();
        }
        let num = rx * rx * ry * ry - rx * rx * yp * yp - ry * ry * xp * xp;
        let den = rx * rx * yp * yp + ry * ry * xp * xp;
        let mut co = if den != 0.0 {
            (num / den).max(0.0).sqrt()
        } else {
            0.0
        };
        if large == sweep {
            co = -co;
        }
        let (cxp, cyp) = (co * rx * yp / ry, -co * ry * xp / rx);
        let (cx, cy) = (
            c * cxp - s * cyp + (x1 + x2) / 2.0,
            s * cxp + c * cyp + (y1 + y2) / 2.0,
        );
        let ang = |ux: f64, uy: f64, vx: f64, vy: f64| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
        let t1 = ang(1.0, 0.0, (xp - cxp) / rx, (yp - cyp) / ry);
        let mut dt = ang(
            (xp - cxp) / rx,
            (yp - cyp) / ry,
            (-xp - cxp) / rx,
            (-yp - cyp) / ry,
        );
        if !sweep && dt > 0.0 {
            dt -= std::f64::consts::TAU;
        }
        if sweep && dt < 0.0 {
            dt += std::f64::consts::TAU;
        }
        for i in 0..=48 {
            let t = t1 + dt * f64::from(i) / 48.0;
            let (ex, ey) = (rx * t.cos(), ry * t.sin());
            pts.push((c * ex - s * ey + cx, s * ex + c * ey + cy));
        }
    }

    fn path(d: &str) -> Vec<(f64, f64)> {
        let t = tokens(d);
        let mut pts = Vec::new();
        let (mut x, mut y, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0);
        let mut cmd = ' ';
        let mut i = 0;
        let is_cmd = |s: &str| s.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
        while i < t.len() {
            if is_cmd(&t[i]) {
                cmd = t[i].chars().next().unwrap();
                i += 1;
            }
            let rel = cmd.is_ascii_lowercase();
            let up = cmd.to_ascii_uppercase();
            if up == 'Z' {
                x = sx;
                y = sy;
                pts.push((x, y));
                // numbers after a close are skipped (none of Core's icons has any)
                cmd = ' ';
                continue;
            }
            let mut next = || {
                let v = t.get(i).map(|s| num(s)).unwrap_or(0.0);
                i += 1;
                v
            };
            let pair =
                |nx: f64, ny: f64, x: f64, y: f64| if rel { (x + nx, y + ny) } else { (nx, ny) };
            match up {
                'M' | 'L' => {
                    let (nx, ny) = (next(), next());
                    (x, y) = pair(nx, ny, x, y);
                    if up == 'M' {
                        (sx, sy) = (x, y);
                        cmd = if rel { 'l' } else { 'L' };
                    }
                    pts.push((x, y));
                }
                'H' => {
                    let nx = next();
                    x = if rel { x + nx } else { nx };
                    pts.push((x, y));
                }
                'V' => {
                    let ny = next();
                    y = if rel { y + ny } else { ny };
                    pts.push((x, y));
                }
                'C' | 'S' | 'Q' | 'T' => {
                    let k = match up {
                        'C' => 3,
                        'S' | 'Q' => 2,
                        _ => 1,
                    };
                    let mut ps = Vec::new();
                    for _ in 0..k {
                        let (px, py) = (next(), next());
                        ps.push(pair(px, py, x, y));
                    }
                    let mut ctrl = vec![(x, y)];
                    if up == 'S' || up == 'T' {
                        ctrl.push((x, y));
                    }
                    ctrl.extend(ps);
                    for j in 0..=32 {
                        let u = f64::from(j) / 32.0;
                        let a = 1.0 - u;
                        let p = if ctrl.len() == 4 {
                            let w = [a * a * a, 3.0 * a * a * u, 3.0 * a * u * u, u * u * u];
                            (0..4).fold((0.0, 0.0), |s, n| {
                                (s.0 + w[n] * ctrl[n].0, s.1 + w[n] * ctrl[n].1)
                            })
                        } else {
                            let w = [a * a, 2.0 * a * u, u * u];
                            (0..3).fold((0.0, 0.0), |s, n| {
                                (s.0 + w[n] * ctrl[n].0, s.1 + w[n] * ctrl[n].1)
                            })
                        };
                        pts.push(p);
                    }
                    (x, y) = *ctrl.last().unwrap();
                }
                'A' => {
                    let (rx, ry, phi, large, sweep) = (next(), next(), next(), next(), next());
                    let (nx, ny) = (next(), next());
                    let to = pair(nx, ny, x, y);
                    arc(
                        (x, y),
                        rx,
                        ry,
                        phi,
                        large != 0.0,
                        sweep != 0.0,
                        to,
                        &mut pts,
                    );
                    (x, y) = to;
                }
                _ => i += 1,
            }
        }
        pts
    }

    // the view box, and the drawn area (strokes included): left, top, right, bottom
    fn bounds(svg: &str) -> ([f64; 4], [f64; 4]) {
        let open = &svg[svg.find("<svg").unwrap()..];
        let open = &open[..open.find('>').unwrap()];
        let vb: Vec<f64> = attr(open, "viewBox")
            .unwrap_or_else(|| "0 0 24 24".into())
            .split_whitespace()
            .map(num)
            .collect();
        // the drawing attributes in force: the svg's, then each open g's
        let paint = |tag: &str, under: &[(Option<String>, Option<String>)]| {
            let mut stroke = attr(open, "stroke");
            let mut width = attr(open, "stroke-width");
            for (s, w) in under {
                stroke = s.clone().or(stroke);
                width = w.clone().or(width);
            }
            stroke = attr(tag, "stroke").or(stroke);
            width = attr(tag, "stroke-width").or(width);
            match stroke.as_deref() {
                None | Some("none") => 0.0,
                Some(_) => width.map_or(1.0, |w| num(&w)) / 2.0,
            }
        };
        let mut groups: Vec<(Option<String>, Option<String>)> = Vec::new();
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let mut rest = &svg[svg.find("<svg").unwrap() + 4..];
        while let Some(at) = rest.find('<') {
            let end = at + rest[at..].find('>').unwrap();
            let tag = &rest[at..=end];
            rest = &rest[end + 1..];
            if tag.starts_with("</g") {
                groups.pop();
                continue;
            }
            let name: String = tag[1..]
                .chars()
                .take_while(|c| c.is_ascii_alphabetic())
                .collect();
            if name == "g" {
                if !tag.ends_with("/>") {
                    groups.push((attr(tag, "stroke"), attr(tag, "stroke-width")));
                }
                continue;
            }
            let pts = match name.as_str() {
                "path" => path(&attr(tag, "d").unwrap()),
                "circle" => {
                    let (cx, cy, r) = (
                        num(&attr(tag, "cx").unwrap()),
                        num(&attr(tag, "cy").unwrap()),
                        num(&attr(tag, "r").unwrap()),
                    );
                    vec![(cx - r, cy - r), (cx + r, cy + r)]
                }
                "rect" => {
                    let x = attr(tag, "x").map_or(0.0, |v| num(&v));
                    let y = attr(tag, "y").map_or(0.0, |v| num(&v));
                    let (w, h) = (
                        num(&attr(tag, "width").unwrap()),
                        num(&attr(tag, "height").unwrap()),
                    );
                    vec![(x, y), (x + w, y + h)]
                }
                _ => continue,
            };
            let sw = paint(tag, &groups);
            for (x, y) in pts {
                b = [
                    b[0].min(x - sw),
                    b[1].min(y - sw),
                    b[2].max(x + sw),
                    b[3].max(y + sw),
                ];
            }
        }
        ([vb[0], vb[1], vb[2], vb[3]], b)
    }

    #[test]
    fn icons_fit() {
        let mut problems = Vec::new();
        for (name, bytes) in super::ICONS {
            let svg = std::str::from_utf8(bytes).unwrap();
            let (vb, b) = bounds(svg);
            let k = vb[2] / 24.0;
            let mut said = Vec::new();
            if b[0] < vb[0] + k - 1e-3
                || b[1] < vb[1] + k - 1e-3
                || b[2] > vb[0] + vb[2] - k + 1e-3
                || b[3] > vb[1] + vb[3] - k + 1e-3
            {
                said.push(format!(
                    "within 1px of its edge ({:.2} {:.2} {:.2} {:.2})",
                    b[0], b[1], b[2], b[3]
                ));
            }
            let (cx, cy) = (
                (b[0] + b[2]) / 2.0 - vb[0] - vb[2] / 2.0,
                (b[1] + b[3]) / 2.0 - vb[1] - vb[3] / 2.0,
            );
            if cx.abs() > 1.5 * k || cy.abs() > 1.5 * k {
                said.push(format!("off centre by {:.2}, {:.2}", cx / k, cy / k));
            }
            let allowed = ALLOWED.iter().any(|(n, _)| n == name);
            if !said.is_empty() && !allowed {
                problems.push(format!("{name}: {}", said.join("; ")));
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    #[test]
    fn the_allowed_ones_are_icons_and_say_why() {
        for (name, why) in ALLOWED {
            assert!(super::svg(name).is_some(), "{name}");
            assert!(why.len() > 20, "{name}");
        }
    }

    #[test]
    fn the_reader_follows_arcs_and_curves() {
        // a circle drawn as two arcs round (12, 12)
        let pts = path("M12,4a8,8 0 1 1 0,16a8,8 0 1 1 0,-16z");
        let (x0, x1) = pts
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
        assert!(
            (x0 - 4.0).abs() < 0.05 && (x1 - 20.0).abs() < 0.05,
            "{x0} {x1}"
        );
        // numbers run together, as minified icons write them
        assert_eq!(tokens("m13 12-3 5h4l-3 5").len(), 10);
        assert_eq!(tokens(".6-2.2z"), [".6", "-2.2", "z"]);
        let ([.., w, _], b) = bounds(include_str!("../ui/icons/share.svg"));
        assert_eq!(w, 24.0);
        assert!(b[0] >= 1.0 && b[2] <= 23.0);
    }
}
