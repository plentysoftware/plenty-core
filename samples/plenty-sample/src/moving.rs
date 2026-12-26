//! Move in the sample: an Export everything file sent to "a phone nearby" (this same phone, over loopback, so nothing
//! is opened on the Wi-Fi) and received back, opened and checked.

use std::io::{Cursor, Read};
use std::sync::Mutex;

use plenty_backup::everything::{self, Entry, Info, Part};
use plenty_backup::lan::{self, Offer};
use plenty_ui::words::{fill, word};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::SampleWindow;

static OFFER: Mutex<Option<Offer>> = Mutex::new(None);

/// The sample's Export everything file.
pub fn file() -> Option<Vec<u8>> {
    let info = Info {
        app: "org.plentysoftware.sample".into(),
        app_name: "Plenty sample".into(),
        version: Some("0.1".into()),
        made: 0,
    };
    let parts = vec![
        Part::new(everything::DATA, &[everything::DATA], || {
            Ok(Entry::bytes(
                "data/things.json",
                br#"[{"name":"Bins out"},{"name":"Call the plumber"}]"#.to_vec(),
            ))
        }),
        Part::new(everything::SETTINGS, &[everything::SETTINGS], || {
            Ok(Entry::bytes(
                "settings.json",
                br#"{"Prefs":{"plenty_bold":{"t":"b","v":true}}}"#.to_vec(),
            ))
        }),
        Part::new(everything::CONNECT, &[everything::CONNECT], || {
            Ok(Entry::bytes(
                "connect.json",
                br#"{"joined":false}"#.to_vec(),
            ))
        }),
    ];
    let mut out = Cursor::new(Vec::new());
    everything::write(&mut out, parts, &info).ok()?;
    Some(out.into_inner())
}

/// Offers the file and shows the QR code.
pub fn send(w: &SampleWindow) {
    let Some(bytes) = file() else { return };
    let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else {
        return;
    };
    let Ok(port) = listener.local_addr().map(|a| a.port()) else {
        return;
    };
    let offer = Offer::new("127.0.0.1", port, "sample", "Plenty sample");
    *OFFER.lock().unwrap_or_else(|e| e.into_inner()) = Some(offer.clone());
    let size = bytes.len() as u64;
    let served = offer.clone();
    std::thread::spawn(move || {
        lan::serve(&listener, &served, size, &move || {
            Ok(Box::new(Cursor::new(bytes.clone())) as Box<dyn Read>)
        });
    });
    if let Some((wd, ht, px)) = plenty_ui::qr::rgba(&offer.link(), 6) {
        let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&px, wd, ht);
        w.set_qr(Image::from_rgba8(buf));
    }
    w.set_qr_title(plenty_ui::words::no_lone_word(word("plenty_move_nearby")).into());
    w.set_qr_label(word("plenty_move_nearby_qr").into());
    w.set_qr_hint(fill("plenty_move_nearby_hint", &["Plenty sample"]).into());
    w.set_dialog(6);
}

/// Receives what's offered (as scanning the code would), opens it, and says what came.
pub fn receive(w: &SampleWindow) {
    let Some(offer) = OFFER.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
        w.set_message("Send it first".into());
        return;
    };
    let weak = w.as_weak();
    std::thread::spawn(move || {
        let mut got = Vec::new();
        let said = match lan::receive(&offer, &mut got) {
            Ok(()) => {
                let mut data = Vec::new();
                match everything::open(Cursor::new(got), &mut data) {
                    Ok(Some(o)) => format!(
                        "Received: {} ({} bytes of data)",
                        o.parts().join(", "),
                        data.len()
                    ),
                    Ok(None) => word("plenty_move_not_understood").to_string(),
                    Err(e) => e.to_string(),
                }
            }
            Err(e) => e.to_string(),
        };
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(w) = weak.upgrade() {
                w.set_message(said.into());
            }
        });
    });
}

/// What an everything file holds, in a line.
pub fn opened(got: Vec<u8>) -> String {
    let mut data = Vec::new();
    match everything::open(Cursor::new(got), &mut data) {
        Ok(Some(o)) => format!(
            "Opened: {} ({} bytes of data)",
            o.parts().join(", "),
            data.len()
        ),
        Ok(None) => word("plenty_move_not_understood").to_string(),
        Err(e) => e.to_string(),
    }
}
