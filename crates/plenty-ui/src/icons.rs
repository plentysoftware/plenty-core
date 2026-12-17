//! The Plenty icons by name, as SVG (`ui/icons/`): today's apps' own row icons (converted by `tools/icons/convert.py`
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
    ("speaker", include_bytes!("../ui/icons/speaker.svg")),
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
