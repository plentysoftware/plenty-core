//! Texts and picture messages for the default texting app (docs/SHELL.md "Calls and texts"; branch `talk-core`):
//! sending through Android's SmsManager, picture messages as the MMS standard's bytes (built and read by the app),
//! and the conversation for a set of numbers. Arriving texts and the answers to sending come as `telecom` events.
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

    /// The conversation for these numbers (made if new), or `None` when not allowed.
    pub fn thread(phone: &Phone, numbers: &[String]) -> Option<i64> {
        let j = serde_json::to_string(numbers).ok()?;
        jcall::long(phone, SMS, "thread", true, &[Arg::S(&j)]).filter(|t| *t >= 0)
    }
}

#[cfg(target_os = "android")]
pub use android::{download_mms, send, send_mms, thread};

#[cfg(test)]
mod tests {
    use super::*;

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
