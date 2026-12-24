//! Texts and picture messages for the default texting app (docs/SHELL.md "Calls and texts"; branch `talk-core`):
//! sending through Android's SmsManager, picture messages as the MMS standard's bytes (built and read by the app),
//! the conversation for a set of numbers, and texts put back into Android's store in bulk (Plenty Core 0.34.6).
//! Arriving texts and the answers to sending come as `telecom` events.
//! Numbers and words are personal: never logged.

use serde_json::json;

/// A text to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    /// To.
    pub address: String,
    /// The words (split into parts by Android).
    pub body: String,
    /// The SIM's subscription, or -1 for the phone's choice.
    pub sub: i64,
    /// The app's id for the sent and delivered answers.
    pub id: String,
    /// Ask for a delivery report.
    pub delivery: bool,
}

impl Outgoing {
    /// As the Java reads it.
    pub fn to_json(&self) -> String {
        json!({"address": self.address, "body": self.body, "sub": self.sub, "id": self.id, "delivery": self.delivery})
            .to_string()
    }
}

/// A text for `add_texts` (Plenty Core 0.34.6): one already sent or received, from a backup or another phone.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoredText {
    /// The other person's number.
    pub address: String,
    /// Its box ([`sms_box::INBOX`] received, [`sms_box::SENT`] sent).
    pub kind: i64,
    /// When (ms since 1970).
    pub date: i64,
    /// The words.
    pub body: String,
    /// Read already.
    pub read: bool,
    /// The SIM's subscription, or -1 for none.
    pub sub: i64,
}

/// The list `add_texts` takes.
pub fn texts_json(texts: &[StoredText]) -> String {
    serde_json::Value::Array(
        texts
            .iter()
            .map(|t| {
                json!({
                    "address": t.address,
                    "type": t.kind,
                    "date": t.date,
                    "body": t.body,
                    "read": t.read,
                    "seen": true,
                    "sub": t.sub,
                })
            })
            .collect(),
    )
    .to_string()
}

/// Android's SMS store's boxes (`Telephony.Sms.MESSAGE_TYPE_*`).
pub mod sms_box {
    /// Received.
    pub const INBOX: i64 = 1;
    /// Sent.
    pub const SENT: i64 = 2;
    /// A draft.
    pub const DRAFT: i64 = 3;
    /// Waiting to go.
    pub const OUTBOX: i64 = 4;
    /// Didn't go.
    pub const FAILED: i64 = 5;
    /// Queued.
    pub const QUEUED: i64 = 6;
}

/// Android's text store addresses.
pub mod address {
    /// Every SMS.
    pub const SMS: &str = "content://sms";
    /// Received SMS.
    pub const SMS_INBOX: &str = "content://sms/inbox";
    /// Every MMS.
    pub const MMS: &str = "content://mms";
    /// MMS parts.
    pub const MMS_PARTS: &str = "content://mms/part";
    /// The conversations.
    pub const CONVERSATIONS: &str = "content://mms-sms/conversations?simple=true";
    /// The numbers behind conversations' recipient ids.
    pub const CANONICAL: &str = "content://mms-sms/canonical-addresses";
}

#[cfg(target_os = "android")]
mod android {
    use super::Outgoing;
    use crate::jcall::{self, Arg};
    use crate::phone::Phone;

    const SMS: &str = "org.plentysoftware.shell.PlentySms";

    /// Sends a text. False when it couldn't be handed to Android.
    pub fn send(phone: &Phone, text: &Outgoing) -> bool {
        jcall::yes(phone, SMS, "send", true, &[Arg::S(&text.to_json())])
    }

    /// Sends a picture message (an m-send-req's bytes, base64) on a SIM, with the app's id for the answer.
    pub fn send_mms(phone: &Phone, pdu_base64: &str, sub: i64, id: &str) -> bool {
        let j = serde_json::json!({"pdu": pdu_base64, "sub": sub, "id": id}).to_string();
        jcall::yes(phone, SMS, "sendMms", true, &[Arg::S(&j)])
    }

    /// Fetches a picture message from the carrier's address; the bytes come as `mms_downloaded`.
    pub fn download_mms(phone: &Phone, url: &str, sub: i64, id: &str) -> bool {
        let j = serde_json::json!({"url": url, "sub": sub, "id": id}).to_string();
        jcall::yes(phone, SMS, "downloadMms", true, &[Arg::S(&j)])
    }

    /// Puts texts into Android's SMS store at once (Plenty Core 0.34.6; `texts_json` makes the list): each
    /// in its conversation, in batches of 500. Gives each text's row id in the same order as the list: the new
    /// row's, or the row already there for a text already in (the same number, box, second and words), so the same
    /// file brought in twice doubles nothing and a sync can link every text to its shared id. `None` in the list for
    /// an entry that wasn't a text; `None` overall while the app isn't the default texting app (Android lets only
    /// that one write).
    pub fn add_texts(phone: &Phone, json: &str) -> Option<Vec<Option<String>>> {
        crate::telecom::row_ids(&jcall::text(phone, SMS, "addTexts", true, &[Arg::S(json)])?)
    }

    /// The conversation for these numbers (made if new), or `None` when not allowed.
    pub fn thread(phone: &Phone, numbers: &[String]) -> Option<i64> {
        let j = serde_json::to_string(numbers).ok()?;
        jcall::long(phone, SMS, "thread", true, &[Arg::S(&j)]).filter(|t| *t >= 0)
    }
}

#[cfg(target_os = "android")]
pub use android::{add_texts, download_mms, send, send_mms, thread};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_for_the_bulk_insert() {
        let t = StoredText {
            address: "0400".into(),
            kind: sms_box::SENT,
            date: 1_766_000_000_000,
            body: "on my way".into(),
            read: true,
            sub: -1,
        };
        let v: serde_json::Value = serde_json::from_str(&texts_json(&[t])).unwrap_or_default();
        assert_eq!(
            v,
            json!([{"address": "0400", "type": 2, "date": 1_766_000_000_000_i64, "body": "on my way",
                "read": true, "seen": true, "sub": -1}])
        );
    }

    #[test]
    fn a_text_for_the_java() {
        let o = Outgoing {
            address: "0400".into(),
            body: "hi".into(),
            sub: -1,
            id: "t1".into(),
            delivery: false,
        };
        // key order depends on serde_json's features across the workspace: compare as JSON
        let v: serde_json::Value = serde_json::from_str(&o.to_json()).unwrap_or_default();
        assert_eq!(
            v,
            serde_json::json!({"address": "0400", "body": "hi", "delivery": false, "id": "t1", "sub": -1})
        );
    }
}
