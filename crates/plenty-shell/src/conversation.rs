//! Message notices (Plenty Core 0.34.5): what a text's notification says about who sent it, so Android treats it as
//! a conversation. Plain Rust, tested on the computer; [`crate::notify::show_message`] hands it to Android's
//! `Notification.MessagingStyle`, with `CATEGORY_MESSAGE`, a `Person` for the sender (the contact's lookup address,
//! else `tel:` and the number, and whether they're starred) and the conversation's shortcut id. Do Not Disturb's and
//! Bedtime's "messages from contacts" and "from starred contacts" match the sender through that address, and
//! Android 11 and later list the notice under Conversations.
//!
//! ```
//! use plenty_shell::conversation::{Message, Person};
//! let sam = Person { name: "Sam".into(), number: "0412 345 678".into(), ..Person::default() };
//! assert_eq!(sam.uri().as_deref(), Some("tel:0412345678"));
//! let m = Message::one(sam);
//! let lines = m.shown_lines("See you at 6", 1_000);
//! assert_eq!(lines.len(), 1);
//! assert_eq!(lines[0].text, "See you at 6");
//! ```

use serde_json::{json, Value};

/// Android's `Notification.CATEGORY_MESSAGE`.
pub const CATEGORY: &str = "msg";

/// The most lines a message notice shows (Android's `MessagingStyle.MAXIMUM_RETAINED_MESSAGES`).
pub const MOST_LINES: usize = 25;

/// Someone in a conversation, as Android's `Person` on a message notice.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Person {
    /// The name shown: the contact's, or the number as the app writes it.
    pub name: String,
    /// The contact's lookup address (`content://com.android.contacts/contacts/lookup/<key>/<id>`, from
    /// `ContactsContract.Contacts.getLookupUri`), "" when the sender isn't a contact.
    pub lookup: String,
    /// The phone number: the address Android is given (`tel:`) when there's no lookup address.
    pub number: String,
    /// Starred in Contacts (Android's `Person.setImportant`): with the address, how "starred contacts" in Do Not
    /// Disturb and priority conversations know them.
    pub starred: bool,
}

impl Person {
    /// The address Android matches against the contacts: the lookup address, else `tel:` and the number (its
    /// digits, a leading `+`, `*`, and `#` written `%23`), else none.
    pub fn uri(&self) -> Option<String> {
        let lookup = self.lookup.trim();
        if !lookup.is_empty() {
            return Some(lookup.to_string());
        }
        let mut n = String::new();
        for c in self.number.trim().chars() {
            match c {
                '0'..='9' | '*' => n.push(c),
                '+' if n.is_empty() => n.push(c),
                '#' => n.push_str("%23"),
                _ => {}
            }
        }
        if n.is_empty() || n == "+" {
            None
        } else {
            Some(format!("tel:{n}"))
        }
    }

    /// What tells people apart in one notice (Android's `Person.setKey`): the address, else the name.
    pub fn key(&self) -> String {
        self.uri().unwrap_or_else(|| self.name.trim().to_string())
    }
}

/// One line of a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Line {
    /// Its words.
    pub text: String,
    /// When, in ms since 1970.
    pub at_ms: i64,
    /// Who wrote it: `None` for a line sent from this phone.
    pub from: Option<Person>,
}

/// A message notice's conversation: who it's with, what was said, and the conversation's shortcut.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Message {
    /// Who the conversation is with: a one-to-one text's sender, or the one who wrote last in a group.
    pub person: Person,
    /// The others in a group (each added to the notice, so Do Not Disturb can match any of them).
    pub others: Vec<Person>,
    /// A group's name ("" for a text between two people).
    pub group: String,
    /// How this phone's own lines are named ("You"); "" says "You".
    pub me: String,
    /// The lines, oldest first; empty shows the notice's words as one line from `person`, now.
    pub lines: Vec<Line>,
    /// The id of the conversation's long-lived shortcut, one per thread ("" for none): the shell makes it (Android 11
    /// and later: long-lived, a conversation, with the people in it, opening the app at the notice's `open`),
    /// reports it used and puts it on the notice, so Android lists the notice with the conversations (priority
    /// conversations and bubbles too).
    pub shortcut: String,
    /// The shortcut's words (the person's or the group's name when "").
    pub shortcut_label: String,
    /// Keep the lines of this notice already showing (read back from Android) before these, so a second text adds
    /// to the notice instead of replacing it. After a reply, show the notice again with only the reply as a line
    /// from this phone (`from: None`), this on and the notice `silent`, so it shows the reply went without a sound.
    pub keep_earlier: bool,
    /// Offer the conversation as a chat bubble (Plenty Core 0.35.1, C-T3; off by default, Declan 28 Dec: Talk's own
    /// switch decides): Android 11 and later, with [`Message::shortcut`] set. Android still asks the person (its own
    /// bubbles setting), and the app's activity must be resizeable and allowed embedded in its manifest.
    pub bubble: bool,
}

impl Message {
    /// A text from one person, the notice's own words its only line.
    pub fn one(person: Person) -> Message {
        Message {
            person,
            ..Message::default()
        }
    }

    /// Whether it's a group conversation (a name, or more than one other person).
    pub fn is_group(&self) -> bool {
        !self.group.trim().is_empty() || !self.others.is_empty()
    }

    /// How this phone's own lines are named.
    pub fn me_name(&self) -> String {
        let me = self.me.trim();
        if me.is_empty() {
            "You".to_string()
        } else {
            me.to_string()
        }
    }

    /// The lines shown, oldest first: the newest [`MOST_LINES`] with words, in time order; or, with none, `text`
    /// from `person` at `now_ms`.
    pub fn shown_lines(&self, text: &str, now_ms: i64) -> Vec<Line> {
        let mut lines: Vec<Line> = self
            .lines
            .iter()
            .filter(|l| !l.text.trim().is_empty())
            .cloned()
            .collect();
        lines.sort_by_key(|l| l.at_ms);
        if lines.len() > MOST_LINES {
            lines.drain(..lines.len() - MOST_LINES);
        }
        if lines.is_empty() {
            lines.push(Line {
                text: text.to_string(),
                at_ms: now_ms,
                from: Some(self.person.clone()),
            });
        }
        lines
    }

    /// Everyone the notice names to Android (`Notification.Builder.addPerson`): `person`, the others, and anyone
    /// who wrote a line, each once (by [`Person::key`]), only those with an address.
    pub fn people(&self) -> Vec<Person> {
        let mut out: Vec<Person> = Vec::new();
        let from_lines = self.lines.iter().filter_map(|l| l.from.as_ref());
        for p in std::iter::once(&self.person)
            .chain(self.others.iter())
            .chain(from_lines)
        {
            if p.uri().is_some() && !out.iter().any(|q| q.key() == p.key()) {
                out.push(p.clone());
            }
        }
        out
    }

    /// Whether the sender can be answered: not for a sender whose address has letters ("Telstra", "MyGov"), which
    /// can't take a reply (the notice then has no Reply button).
    pub fn can_reply(&self) -> bool {
        let n = self.person.number.trim();
        if self.is_group() {
            return true;
        }
        !n.is_empty() && !n.chars().any(char::is_alphabetic)
    }

    /// What the shell's `PlentyMessages.style` reads: me, the group's name, the lines (each with who wrote it),
    /// everyone in it, whether to keep the earlier lines, and the shortcut (opening the app at `open`).
    pub fn to_json(&self, text: &str, now_ms: i64, open: &str) -> String {
        let mut lines = Vec::new();
        for l in self.shown_lines(text, now_ms) {
            let from = l.from.as_ref().map(person_json);
            lines.push(json!({"text": l.text, "at": l.at_ms, "from": from}));
        }
        let people: Vec<Value> = self.people().iter().map(person_json).collect();
        let label = if !self.shortcut_label.trim().is_empty() {
            self.shortcut_label.trim()
        } else if !self.group.trim().is_empty() {
            self.group.trim()
        } else {
            self.person.name.trim()
        };
        let id = self.shortcut.trim();
        let shortcut = if id.is_empty() {
            Value::Null
        } else {
            json!({"id": id, "label": label, "open": open})
        };
        json!({
            "me": self.me_name(),
            "group": self.group.trim(),
            "lines": lines,
            "people": people,
            "earlier": self.keep_earlier,
            "shortcut": shortcut,
            "bubble": self.bubble && !id.is_empty(),
        })
        .to_string()
    }

    /// The same conversation with only the app's plain words (private notifications, [`crate::lockscreen`]): one
    /// line, `text`, from `title`, with no group name, so nothing said shows. Whose it is stays with Android (the
    /// addresses, never shown), so Do Not Disturb still knows the sender.
    pub fn private(&self, title: &str, text: &str, now_ms: i64) -> Message {
        let mut person = self.person.clone();
        person.name = title.to_string();
        Message {
            person: person.clone(),
            others: self.others.clone(),
            group: String::new(),
            me: self.me.clone(),
            lines: vec![Line {
                text: text.to_string(),
                at_ms: now_ms,
                from: Some(person),
            }],
            shortcut: self.shortcut.clone(),
            shortcut_label: title.to_string(),
            // the lines showing may hold what was said
            keep_earlier: false,
            // a bubble opens the app itself, behind its lock
            bubble: self.bubble,
        }
    }
}

/// A person as the shell's Java reads it: the name, the address, the key and whether they're starred.
fn person_json(p: &Person) -> Value {
    json!({
        "name": p.name,
        "uri": p.uri().unwrap_or_default(),
        "key": p.key(),
        "starred": p.starred,
    })
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn sam() -> Person {
        Person {
            name: "Sam".into(),
            number: "+61 412 345 678".into(),
            ..Person::default()
        }
    }

    #[test]
    fn the_address_is_the_lookup_else_the_number() {
        let mut p = sam();
        assert_eq!(p.uri().as_deref(), Some("tel:+61412345678"));
        p.lookup = "content://com.android.contacts/contacts/lookup/0r1-ABC/7".into();
        assert_eq!(
            p.uri().as_deref(),
            Some("content://com.android.contacts/contacts/lookup/0r1-ABC/7")
        );
        assert_eq!(p.key(), p.uri().unwrap_or_default());
        let code = Person {
            number: "*#06#".into(),
            ..Person::default()
        };
        assert_eq!(code.uri().as_deref(), Some("tel:*%2306%23"));
        let none = Person {
            name: "Telstra".into(),
            number: "Telstra".into(),
            ..Person::default()
        };
        assert_eq!(none.uri(), None);
        assert_eq!(none.key(), "Telstra");
        let plus = Person {
            number: "+".into(),
            ..Person::default()
        };
        assert_eq!(plus.uri(), None);
    }

    #[test]
    fn lines_are_the_newest_in_time_order() {
        let mut m = Message::one(sam());
        for i in 0..30 {
            m.lines.push(Line {
                text: format!("line {i}"),
                at_ms: 1_000 - i64::from(i),
                from: if i % 2 == 0 { Some(sam()) } else { None },
            });
        }
        m.lines.push(Line {
            text: "  ".into(),
            at_ms: 5_000,
            from: None,
        });
        let shown = m.shown_lines("unused", 9_999);
        assert_eq!(shown.len(), MOST_LINES);
        assert_eq!(shown[MOST_LINES - 1].text, "line 0");
        assert_eq!(shown[0].text, "line 24");
        assert!(shown.windows(2).all(|w| w[0].at_ms <= w[1].at_ms));
    }

    #[test]
    fn with_no_lines_the_notice_words_are_from_the_sender() {
        let m = Message::one(sam());
        let shown = m.shown_lines("Running late", 42);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].at_ms, 42);
        assert_eq!(shown[0].from.as_ref().map(|p| p.name.as_str()), Some("Sam"));
        assert!(!m.is_group());
        assert_eq!(m.me_name(), "You");
    }

    #[test]
    fn everyone_is_named_once_with_an_address() {
        let mut m = Message::one(sam());
        m.group = "Netball".into();
        m.others = vec![
            sam(),
            Person {
                name: "Alex".into(),
                lookup: "content://com.android.contacts/contacts/lookup/x/2".into(),
                starred: true,
                ..Person::default()
            },
            Person {
                name: "no number".into(),
                ..Person::default()
            },
        ];
        let people = m.people();
        assert_eq!(people.len(), 2);
        assert_eq!(people[0].name, "Sam");
        assert!(people[1].starred);
        assert!(m.is_group());
    }

    #[test]
    fn letters_in_the_address_take_no_reply() {
        assert!(Message::one(sam()).can_reply());
        let shop = Person {
            name: "Telstra".into(),
            number: "Telstra".into(),
            ..Person::default()
        };
        assert!(!Message::one(shop).can_reply());
        assert!(!Message::one(Person::default()).can_reply());
    }

    #[test]
    fn the_json_for_the_java() {
        let mut m = Message::one(sam());
        m.shortcut = "thread:3".into();
        m.keep_earlier = true;
        m.lines = vec![
            Line {
                text: "hi".into(),
                at_ms: 1,
                from: Some(sam()),
            },
            Line {
                text: "hello".into(),
                at_ms: 2,
                from: None,
            },
        ];
        let v: serde_json::Value =
            serde_json::from_str(&m.to_json("x", 9, "text:3")).unwrap_or_default();
        assert_eq!(v["me"], "You");
        assert_eq!(v["lines"][0]["from"]["uri"], "tel:+61412345678");
        assert_eq!(v["lines"][0]["from"]["starred"], false);
        assert!(v["lines"][1]["from"].is_null());
        assert_eq!(v["people"][0]["key"], "tel:+61412345678");
        assert_eq!(v["earlier"], true);
        assert_eq!(v["shortcut"]["id"], "thread:3");
        assert_eq!(v["shortcut"]["label"], "Sam");
        assert_eq!(v["shortcut"]["open"], "text:3");
        let none: serde_json::Value =
            serde_json::from_str(&Message::one(sam()).to_json("x", 9, "")).unwrap_or_default();
        assert!(none["shortcut"].is_null());
        assert_eq!(none["lines"][0]["text"], "x");
    }

    #[test]
    fn private_words_hide_what_was_said_but_keep_the_sender() {
        let mut m = Message::one(sam());
        m.group = "Netball".into();
        m.shortcut = "text:0412345678".into();
        m.keep_earlier = true;
        m.lines.push(Line {
            text: "the secret".into(),
            at_ms: 1,
            from: Some(sam()),
        });
        let p = m.private("Plenty Talk", "New message", 7);
        assert_eq!(p.group, "");
        assert_eq!(p.lines.len(), 1);
        assert_eq!(p.lines[0].text, "New message");
        assert_eq!(p.person.name, "Plenty Talk");
        assert_eq!(p.person.uri(), sam().uri());
        assert_eq!(p.shortcut, "text:0412345678");
        assert!(!p.keep_earlier);
        // a bubble only when asked, and only with a shortcut
        assert!(m.to_json("hi", 1, "").contains(r#""bubble":false"#));
        m.bubble = true;
        assert!(m.to_json("hi", 1, "").contains(r#""bubble":true"#));
        let mut lone = Message::one(sam());
        lone.bubble = true;
        assert!(lone.to_json("hi", 1, "").contains(r#""bubble":false"#));
        assert!(p.shown_lines("x", 9).iter().all(|l| l.text != "the secret"));
    }
}
