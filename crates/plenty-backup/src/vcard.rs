//! A contact as a small vCard 3.0 (the Kotlin `PlentyVCard.compact`): names, numbers, emails, work, addresses,
//! birthday, websites, notes, no photo. What a QR code holds when sharing a contact; any phone's camera offers to
//! save it.
//!
//! ```
//! use plenty_backup::vcard::Card;
//! let c = Card { first: "Ann".into(), surname: "Lee".into(), shown: "Ann Lee".into(), phones: vec!["0400 000 000".into()], ..Card::default() };
//! assert_eq!(c.compact(), "BEGIN:VCARD\nVERSION:3.0\nN:Lee;Ann;;;\nFN:Ann Lee\nTEL:0400 000 000\nEND:VCARD");
//! ```

/// What a card holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Card {
    /// Family name.
    pub surname: String,
    /// First name.
    pub first: String,
    /// Middle name.
    pub middle: String,
    /// Before the name (Dr).
    pub prefix: String,
    /// After the name (Jr).
    pub suffix: String,
    /// The name as shown.
    pub shown: String,
    /// Nickname.
    pub nickname: String,
    /// Phone numbers.
    pub phones: Vec<String>,
    /// Email addresses.
    pub emails: Vec<String>,
    /// Workplace.
    pub company: String,
    /// Job.
    pub job: String,
    /// Addresses, each in one line.
    pub addresses: Vec<String>,
    /// Birthday, as the contact keeps it.
    pub birthday: Option<String>,
    /// Websites.
    pub websites: Vec<String>,
    /// Notes.
    pub notes: String,
}

fn esc(v: &str) -> String {
    v.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\n', "\\n")
}

impl Card {
    /// The card as the Kotlin writes it, line for line.
    pub fn compact(&self) -> String {
        let mut s = String::from("BEGIN:VCARD\nVERSION:3.0\n");
        s += &format!(
            "N:{};{};{};{};{}\n",
            esc(&self.surname),
            esc(&self.first),
            esc(&self.middle),
            esc(&self.prefix),
            esc(&self.suffix)
        );
        s += &format!("FN:{}\n", esc(&self.shown));
        if !self.nickname.is_empty() {
            s += &format!("NICKNAME:{}\n", esc(&self.nickname));
        }
        for p in &self.phones {
            s += &format!("TEL:{p}\n");
        }
        for e in &self.emails {
            s += &format!("EMAIL:{e}\n");
        }
        if !self.company.is_empty() || !self.job.is_empty() {
            s += &format!("ORG:{}\n", esc(&self.company));
            if !self.job.is_empty() {
                s += &format!("TITLE:{}\n", esc(&self.job));
            }
        }
        for a in &self.addresses {
            s += &format!("ADR:;;{};;;;\n", esc(a));
        }
        if let Some(b) = &self.birthday {
            s += &format!("BDAY:{b}\n");
        }
        for w in &self.websites {
            s += &format!("URL:{w}\n");
        }
        if !self.notes.is_empty() {
            s += &format!("NOTE:{}\n", esc(&self.notes));
        }
        s += "END:VCARD";
        s
    }
}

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
    fn everything_in_the_kotlin_order_and_escaped() {
        let c = Card {
            surname: "O'Neil; Jr".into(),
            first: "Sam".into(),
            shown: "Sam, the plumber".into(),
            nickname: "Sammy".into(),
            phones: vec!["1".into(), "2".into()],
            emails: vec!["s@example.org".into()],
            job: "Plumber".into(),
            addresses: vec!["1 Long St\nTown".into()],
            birthday: Some("1990-02-03".into()),
            websites: vec!["https://example.org".into()],
            notes: "Back\\door".into(),
            ..Card::default()
        };
        let want = "BEGIN:VCARD\nVERSION:3.0\nN:O'Neil\\; Jr;Sam;;;\nFN:Sam\\, the plumber\nNICKNAME:Sammy\nTEL:1\nTEL:2\nEMAIL:s@example.org\nORG:\nTITLE:Plumber\nADR:;;1 Long St\\nTown;;;;\nBDAY:1990-02-03\nURL:https://example.org\nNOTE:Back\\\\door\nEND:VCARD";
        assert_eq!(c.compact(), want);
    }
}
