//! Reactions and the any-emoji sheet (Plenty Core 0.35.1, T30; Talk handover §4.6): the six quick reactions on the
//! strip over a held bubble (👍 ❤️ 😂 😮 😢 🙏, then +), and every emoji the sheet offers, in its groups, each with
//! the words a search finds it by and a screen reader says. "Used lately" comes first, most recent first, kept by the
//! app as one line ([`Recent::to_line`]). The strip and the sheet are `ReactionStrip` and `EmojiSheet`.
//!
//! ```
//! use plenty_ui::emoji::{search, Group, Recent, QUICK};
//! assert_eq!(QUICK.len(), 6);
//! assert!(search("heart").iter().any(|e| e.glyph == "❤️"));
//! assert!(search("THUMBS").iter().any(|e| e.glyph == "👍"));
//! let mut r = Recent::default();
//! r.used("😂");
//! r.used("🎉");
//! r.used("😂");
//! assert_eq!(r.glyphs(), ["😂", "🎉"]);
//! assert_eq!(Recent::from_line(&r.to_line()), r);
//! assert!(plenty_ui::emoji::in_group(Group::Food).len() > 20);
//! ```

/// The emoji's groups, in the sheet's order (after "Used lately").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Smileys and feelings.
    Smileys,
    /// People and hands.
    People,
    /// Animals and nature.
    Animals,
    /// Food and drink.
    Food,
    /// Sport and things to do.
    Sport,
    /// Travel and places.
    Travel,
    /// Things and symbols.
    Symbols,
}

impl Group {
    /// Every group, in order.
    pub const ALL: [Group; 7] = [
        Group::Smileys,
        Group::People,
        Group::Animals,
        Group::Food,
        Group::Sport,
        Group::Travel,
        Group::Symbols,
    ];

    /// The group's heading.
    pub fn title(self) -> &'static str {
        match self {
            Group::Smileys => "Smileys",
            Group::People => "People",
            Group::Animals => "Animals and nature",
            Group::Food => "Food and drink",
            Group::Sport => "Sport and activities",
            Group::Travel => "Travel and places",
            Group::Symbols => "Things and symbols",
        }
    }

    /// The group's icon on the sheet's row of groups: one of its own emoji.
    pub fn glyph(self) -> &'static str {
        match self {
            Group::Smileys => "😀",
            Group::People => "👋",
            Group::Animals => "🐶",
            Group::Food => "🍎",
            Group::Sport => "⚽",
            Group::Travel => "🚗",
            Group::Symbols => "💡",
        }
    }
}

/// One emoji: what's drawn, its words (searched and spoken), its group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Emoji {
    /// What's drawn.
    pub glyph: &'static str,
    /// Its name, as a screen reader says it and a search finds it ("thumbs up").
    pub name: &'static str,
    /// Its group.
    pub group: Group,
}

/// The six quick reactions, in the strip's order.
pub const QUICK: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

/// How many "Used lately" keeps.
pub const RECENT_MOST: usize = 24;

macro_rules! emoji_table {
    ($($group:ident: [$(($g:literal, $n:literal)),* $(,)?]),* $(,)?) => {
        /// Every emoji the sheet offers, group by group.
        pub const ALL: &[Emoji] = &[$($(Emoji { glyph: $g, name: $n, group: Group::$group }),*),*];
    };
}

emoji_table! {
    Smileys: [
        ("😀", "grinning face"), ("😃", "big smile"), ("😄", "smiling eyes"), ("😁", "beaming face"),
        ("😆", "laughing"), ("😅", "sweat smile"), ("🤣", "rolling on the floor laughing"), ("😂", "tears of joy"),
        ("🙂", "slight smile"), ("🙃", "upside-down face"), ("😉", "wink"), ("😊", "blush"), ("😇", "halo"),
        ("🥰", "smiling with hearts"), ("😍", "heart eyes"), ("🤩", "star-struck"), ("😘", "blowing a kiss"),
        ("😗", "kissing"), ("😚", "kissing closed eyes"), ("😋", "yum"), ("😛", "tongue out"),
        ("😜", "winking tongue"), ("🤪", "zany face"), ("😝", "squinting tongue"), ("🤗", "hug"),
        ("🤭", "hand over mouth"), ("🤫", "shush"), ("🤔", "thinking"), ("🤐", "zipped mouth"),
        ("🤨", "raised eyebrow"), ("😐", "neutral face"), ("😑", "expressionless"), ("😶", "no mouth"),
        ("😏", "smirk"), ("😒", "unamused"), ("🙄", "eye roll"), ("😬", "grimace"), ("😌", "relieved"),
        ("😔", "pensive"), ("😪", "sleepy"), ("😴", "sleeping"), ("😷", "face with mask"), ("🤒", "thermometer face"),
        ("🤕", "bandaged head"), ("🤢", "nauseated"), ("🤧", "sneezing"), ("🥵", "hot face"), ("🥶", "cold face"),
        ("😵", "dizzy face"), ("🤯", "mind blown"), ("🤠", "cowboy hat"), ("🥳", "party face"), ("😎", "sunglasses"),
        ("🤓", "nerd face"), ("🧐", "monocle"), ("😕", "confused"), ("😟", "worried"), ("🙁", "slight frown"),
        ("😮", "open mouth, surprised"), ("😯", "hushed"), ("😲", "astonished"), ("😳", "flushed"),
        ("🥺", "pleading face"), ("😦", "frowning open mouth"), ("😧", "anguished"), ("😨", "fearful"),
        ("😰", "anxious sweat"), ("😥", "sad but relieved"), ("😢", "crying, sad"), ("😭", "loudly crying"),
        ("😱", "screaming in fear"), ("😖", "confounded"), ("😣", "persevering"), ("😞", "disappointed"),
        ("😓", "downcast sweat"), ("😩", "weary"), ("😫", "tired"), ("🥱", "yawning"), ("😤", "huffing"),
        ("😡", "pouting, angry"), ("😠", "angry"), ("🤬", "swearing"), ("😈", "smiling devil"), ("💀", "skull"),
        ("💩", "pile of poo"), ("🤡", "clown"), ("👻", "ghost"), ("👽", "alien"), ("🤖", "robot"),
        ("😺", "smiling cat"), ("😻", "cat heart eyes"), ("🙈", "see-no-evil monkey"), ("🙉", "hear-no-evil monkey"),
        ("🙊", "speak-no-evil monkey"),
    ],
    People: [
        ("👋", "waving hand"), ("🤚", "raised back of hand"), ("✋", "raised hand"), ("🖖", "vulcan salute"),
        ("👌", "OK hand"), ("🤌", "pinched fingers"), ("✌️", "victory hand"), ("🤞", "fingers crossed"),
        ("🤟", "love-you gesture"), ("🤘", "sign of the horns"), ("🤙", "call me hand"), ("👈", "pointing left"),
        ("👉", "pointing right"), ("👆", "pointing up"), ("👇", "pointing down"), ("☝️", "index pointing up"),
        ("👍", "thumbs up"), ("👎", "thumbs down"), ("✊", "raised fist"), ("👊", "fist bump"),
        ("👏", "clapping hands"), ("🙌", "raising hands"), ("👐", "open hands"), ("🤲", "palms up together"),
        ("🤝", "handshake"), ("🙏", "folded hands, please, thank you"), ("✍️", "writing hand"), ("💪", "flexed biceps"),
        ("👀", "eyes"), ("👂", "ear"), ("👃", "nose"), ("🧠", "brain"), ("👶", "baby"), ("🧒", "child"),
        ("👦", "boy"), ("👧", "girl"), ("🧑", "person"), ("👨", "man"), ("👩", "woman"), ("🧓", "older person"),
        ("👴", "old man"), ("👵", "old woman"), ("🙋", "person raising hand"), ("🤷", "shrug"),
        ("🤦", "facepalm"), ("🙇", "person bowing"), ("💁", "person tipping hand"), ("🧑‍🍳", "cook"),
        ("🧑‍🏫", "teacher"), ("🧑‍⚕️", "health worker"), ("👪", "family"), ("💃", "dancing woman"),
        ("🕺", "dancing man"), ("🚶", "person walking"), ("🏃", "person running"),
    ],
    Animals: [
        ("🐶", "dog"), ("🐱", "cat"), ("🐭", "mouse"), ("🐹", "hamster"), ("🐰", "rabbit"), ("🦊", "fox"),
        ("🐻", "bear"), ("🐼", "panda"), ("🐨", "koala"), ("🐯", "tiger"), ("🦁", "lion"), ("🐮", "cow"),
        ("🐷", "pig"), ("🐸", "frog"), ("🐵", "monkey"), ("🐔", "chicken"), ("🐧", "penguin"), ("🐦", "bird"),
        ("🐤", "baby chick"), ("🦆", "duck"), ("🦅", "eagle"), ("🦉", "owl"), ("🦇", "bat"), ("🐺", "wolf"),
        ("🐴", "horse"), ("🦄", "unicorn"), ("🐝", "honeybee"), ("🦋", "butterfly"), ("🐌", "snail"),
        ("🐞", "lady beetle"), ("🐢", "turtle"), ("🐍", "snake"), ("🦎", "lizard"), ("🐙", "octopus"),
        ("🦀", "crab"), ("🐠", "tropical fish"), ("🐬", "dolphin"), ("🐳", "whale"), ("🦈", "shark"),
        ("🐊", "crocodile"), ("🦘", "kangaroo"), ("🦒", "giraffe"), ("🐘", "elephant"), ("🦔", "hedgehog"),
        ("🌵", "cactus"), ("🌲", "evergreen tree"), ("🌳", "tree"), ("🌴", "palm tree"), ("🌱", "seedling"),
        ("🌿", "herb"), ("🍀", "four leaf clover"), ("🍁", "maple leaf"), ("🍂", "fallen leaf"), ("🌷", "tulip"),
        ("🌹", "rose"), ("🌻", "sunflower"), ("🌼", "blossom"), ("🌸", "cherry blossom"), ("💐", "bouquet"),
        ("🍄", "mushroom"), ("🌞", "sun with face"), ("🌙", "crescent moon"), ("⭐", "star"), ("🌈", "rainbow"),
        ("☀️", "sun"), ("⛅", "sun behind cloud"), ("☁️", "cloud"), ("🌧️", "rain cloud"), ("⛈️", "storm"),
        ("❄️", "snowflake"), ("🔥", "fire"), ("💧", "droplet"), ("🌊", "water wave"),
    ],
    Food: [
        ("🍎", "red apple"), ("🍐", "pear"), ("🍊", "orange"), ("🍋", "lemon"), ("🍌", "banana"),
        ("🍉", "watermelon"), ("🍇", "grapes"), ("🍓", "strawberry"), ("🫐", "blueberries"), ("🍒", "cherries"),
        ("🍑", "peach"), ("🥭", "mango"), ("🍍", "pineapple"), ("🥥", "coconut"), ("🥝", "kiwi fruit"),
        ("🍅", "tomato"), ("🥑", "avocado"), ("🥦", "broccoli"), ("🥕", "carrot"), ("🌽", "corn"),
        ("🌶️", "hot pepper"), ("🥔", "potato"), ("🧄", "garlic"), ("🧅", "onion"), ("🍞", "bread"),
        ("🥐", "croissant"), ("🥯", "bagel"), ("🧀", "cheese"), ("🥚", "egg"), ("🍳", "cooking"),
        ("🥞", "pancakes"), ("🥓", "bacon"), ("🍔", "hamburger"), ("🍟", "fries"), ("🍕", "pizza"),
        ("🌭", "hot dog"), ("🥪", "sandwich"), ("🌮", "taco"), ("🌯", "burrito"), ("🥗", "salad"),
        ("🍝", "spaghetti"), ("🍜", "noodles"), ("🍲", "pot of food"), ("🍛", "curry rice"), ("🍣", "sushi"),
        ("🍱", "bento box"), ("🥟", "dumpling"), ("🍤", "fried prawn"), ("🍦", "soft ice cream"), ("🍩", "doughnut"),
        ("🍪", "cookie"), ("🎂", "birthday cake"), ("🍰", "cake"), ("🧁", "cupcake"), ("🥧", "pie"),
        ("🍫", "chocolate"), ("🍬", "lolly"), ("🍯", "honey"), ("☕", "coffee"), ("🍵", "tea"),
        ("🥤", "cup with straw"), ("🧃", "juice box"), ("🍺", "beer"), ("🍻", "cheers"), ("🥂", "clinking glasses"),
        ("🍷", "wine"), ("🍸", "cocktail"), ("🧊", "ice"),
    ],
    Sport: [
        ("⚽", "soccer ball"), ("🏀", "basketball"), ("🏈", "american football"), ("🏉", "rugby football"),
        ("⚾", "baseball"), ("🎾", "tennis"), ("🏐", "volleyball"), ("🏏", "cricket"), ("🏑", "hockey"),
        ("🏓", "ping pong"), ("🏸", "badminton"), ("🥊", "boxing glove"), ("⛳", "golf"), ("🎣", "fishing"),
        ("🏊", "swimming"), ("🏄", "surfing"), ("🚴", "cycling"), ("🧘", "yoga"), ("🏋️", "weight lifting"),
        ("🎿", "skis"), ("⛸️", "ice skate"), ("🛹", "skateboard"), ("🏆", "trophy"), ("🥇", "gold medal"),
        ("🥈", "silver medal"), ("🥉", "bronze medal"), ("🏅", "medal"), ("🎉", "party popper"), ("🎊", "confetti"),
        ("🎈", "balloon"), ("🎁", "present"), ("🎄", "christmas tree"), ("🎃", "jack-o-lantern"), ("🎆", "fireworks"),
        ("🎨", "art"), ("🎭", "theatre"), ("🎬", "film"), ("🎤", "microphone"), ("🎧", "headphones"),
        ("🎸", "guitar"), ("🎹", "piano"), ("🥁", "drum"), ("🎮", "video game"), ("🎲", "dice"), ("🧩", "puzzle piece"),
        ("♟️", "chess pawn"), ("📚", "books"),
    ],
    Travel: [
        ("🚗", "car"), ("🚕", "taxi"), ("🚌", "bus"), ("🚑", "ambulance"), ("🚒", "fire engine"),
        ("🚓", "police car"), ("🚚", "truck"), ("🚜", "tractor"), ("🏍️", "motorcycle"), ("🚲", "bicycle"),
        ("🛴", "scooter"), ("🚂", "train"), ("🚆", "fast train"), ("🚇", "metro"), ("🚊", "tram"),
        ("✈️", "aeroplane"), ("🚁", "helicopter"), ("🚀", "rocket"), ("⛵", "sailboat"), ("🚤", "speedboat"),
        ("🛳️", "ship"), ("⚓", "anchor"), ("⛽", "fuel pump"), ("🚦", "traffic light"), ("🗺️", "map"),
        ("🧭", "compass"), ("🏔️", "snowy mountain"), ("🏕️", "camping"), ("🏖️", "beach"), ("🏝️", "island"),
        ("🏠", "house"), ("🏡", "house with garden"), ("🏢", "office"), ("🏥", "hospital"), ("🏫", "school"),
        ("🏪", "shop"), ("⛪", "church"), ("🏰", "castle"), ("🎡", "ferris wheel"), ("🎢", "roller coaster"),
        ("🌉", "bridge at night"), ("🌅", "sunrise"), ("🌃", "night with stars"), ("🗽", "statue"),
    ],
    Symbols: [
        ("❤️", "red heart"), ("🧡", "orange heart"), ("💛", "yellow heart"), ("💚", "green heart"),
        ("💙", "blue heart"), ("💜", "purple heart"), ("🖤", "black heart"), ("🤍", "white heart"),
        ("💔", "broken heart"), ("💕", "two hearts"), ("💖", "sparkling heart"), ("💯", "hundred points"),
        ("✨", "sparkles"), ("💥", "collision"), ("💫", "dizzy"), ("💬", "speech bubble"), ("💤", "zzz"),
        ("✅", "check mark"), ("❌", "cross mark"), ("❓", "question mark"), ("❗", "exclamation mark"),
        ("⚠️", "warning"), ("🔔", "bell"), ("🔕", "bell off"), ("📌", "pin"), ("📍", "location pin"),
        ("📎", "paperclip"), ("✂️", "scissors"), ("🔒", "locked"), ("🔑", "key"), ("💡", "light bulb"),
        ("🔋", "battery"), ("📱", "mobile phone"), ("💻", "laptop"), ("⌚", "watch"), ("📷", "camera"),
        ("📞", "telephone"), ("✉️", "envelope"), ("📦", "package"), ("📅", "calendar"), ("⏰", "alarm clock"),
        ("⌛", "hourglass"), ("💰", "money bag"), ("💳", "credit card"), ("🛒", "shopping trolley"),
        ("🎵", "music note"), ("🔊", "loud speaker"), ("♻️", "recycling"), ("🆗", "OK button"), ("🆕", "new button"),
        ("🆘", "SOS"), ("➕", "plus"), ("➖", "minus"), ("✖️", "multiply"), ("💲", "dollar"), ("🚫", "prohibited"),
        ("🏳️‍🌈", "rainbow flag"), ("🇦🇺", "flag: Australia"),
    ],
}

/// Every emoji in a group, in order.
pub fn in_group(g: Group) -> Vec<Emoji> {
    ALL.iter().filter(|e| e.group == g).copied().collect()
}

/// The emoji whose name holds every word typed (any order, capitals ignored); a typed emoji finds itself. Nothing
/// typed: none (the sheet shows its groups then).
pub fn search(typed: &str) -> Vec<Emoji> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let words: Vec<&str> = typed.split_whitespace().collect();
    ALL.iter()
        .filter(|e| e.glyph == typed || words.iter().all(|w| e.name.to_lowercase().contains(w)))
        .copied()
        .collect()
}

/// An emoji's name for a screen reader, or the glyph itself when it isn't in the sheet.
pub fn name(glyph: &str) -> String {
    ALL.iter()
        .find(|e| e.glyph == glyph)
        .map_or_else(|| glyph.to_string(), |e| e.name.to_string())
}

/// What the any-emoji sheet shows under its search box: with words typed, what they find ("3 found", or "Nothing
/// found"); otherwise `group` 0 is "Used lately" (the six quick ones until something's been used) and 1 to 7 the
/// groups in [`Group::ALL`]'s order. Gives the heading and the emoji (glyph, name).
///
/// ```
/// use plenty_ui::emoji::{for_sheet, Recent};
/// let (title, shown) = for_sheet(0, "", &Recent::default());
/// assert_eq!((title.as_str(), shown.len()), ("Used lately", 6));
/// assert_eq!(for_sheet(1, "", &Recent::default()).0, "Smileys");
/// assert_eq!(for_sheet(0, "zzzqqq", &Recent::default()).0, "Nothing found");
/// ```
pub fn for_sheet(group: usize, typed: &str, recent: &Recent) -> (String, Vec<(String, String)>) {
    let pair = |e: &Emoji| (e.glyph.to_string(), e.name.to_string());
    if !typed.trim().is_empty() {
        let found: Vec<(String, String)> = search(typed).iter().map(pair).collect();
        let title = match found.len() {
            0 => "Nothing found".to_string(),
            n => format!("{n} found"),
        };
        return (title, found);
    }
    match group.checked_sub(1).and_then(|g| Group::ALL.get(g)) {
        Some(g) => (
            g.title().to_string(),
            in_group(*g).iter().map(pair).collect(),
        ),
        None => {
            let used = recent.glyphs();
            let glyphs: Vec<&str> = if used.is_empty() {
                QUICK.to_vec()
            } else {
                used
            };
            let shown = glyphs.iter().map(|g| (g.to_string(), name(g))).collect();
            ("Used lately".to_string(), shown)
        }
    }
}

/// "Used lately": the emoji chosen, most recent first, at most [`RECENT_MOST`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Recent {
    glyphs: Vec<String>,
}

impl Recent {
    /// One was chosen: it goes first (once).
    pub fn used(&mut self, glyph: &str) {
        self.glyphs.retain(|g| g != glyph);
        self.glyphs.insert(0, glyph.to_string());
        self.glyphs.truncate(RECENT_MOST);
    }

    /// The emoji, most recent first.
    pub fn glyphs(&self) -> Vec<&str> {
        self.glyphs.iter().map(String::as_str).collect()
    }

    /// As one line for the app's settings (each emoji followed by a tab).
    pub fn to_line(&self) -> String {
        self.glyphs.iter().map(|g| format!("{g}\t")).collect()
    }

    /// From [`Recent::to_line`]'s line.
    pub fn from_line(line: &str) -> Recent {
        let mut glyphs: Vec<String> = line
            .split('\t')
            .filter(|g| !g.trim().is_empty())
            .map(str::to_string)
            .collect();
        glyphs.truncate(RECENT_MOST);
        Recent { glyphs }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_group_has_its_emoji_and_names_are_there() {
        for g in Group::ALL {
            assert!(in_group(g).len() >= 30, "{g:?}");
            assert!(ALL.iter().any(|e| e.glyph == g.glyph()), "{g:?}'s icon");
        }
        for q in QUICK {
            assert!(ALL.iter().any(|e| e.glyph == q), "{q} is on the sheet too");
        }
        assert!(ALL
            .iter()
            .all(|e| !e.name.is_empty() && !e.glyph.is_empty()));
        assert_eq!(name("🙏"), "folded hands, please, thank you");
        assert_eq!(name("x"), "x");
    }

    #[test]
    fn search_finds_by_any_word() {
        assert!(search("please").iter().any(|e| e.glyph == "🙏"));
        assert!(search("cry sad").iter().any(|e| e.glyph == "😢"));
        assert!(search("   ").is_empty());
        assert!(search("🎉").iter().any(|e| e.glyph == "🎉"));
        assert!(search("zzzqqq").is_empty());
    }

    #[test]
    fn used_lately_keeps_the_newest() {
        let mut r = Recent::default();
        for e in ALL.iter().take(30) {
            r.used(e.glyph);
        }
        assert_eq!(r.glyphs().len(), RECENT_MOST);
        assert_eq!(r.glyphs().first().copied(), ALL.get(29).map(|e| e.glyph));
        assert_eq!(Recent::from_line("").glyphs().len(), 0);
    }
}
