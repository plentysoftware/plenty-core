//! Pairing in the sample: this phone shows a code (on loopback, standing in for the other phone, which agrees by
//! itself), and scans it; the person checks the six digits and says whether they match.

use std::cell::RefCell;
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::Mutex;

use plenty_crypto::keys::{new_secret, random_bytes, spki};
use plenty_sync::phone::wire::{pair_answer, pair_ask, PairOffer};
use plenty_ui::words::{fill, word};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::settings::State;
use crate::SampleWindow;

static OFFER: Mutex<Option<PairOffer>> = Mutex::new(None);
static ANSWER: Mutex<Option<mpsc::Sender<bool>>> = Mutex::new(None);

/// This phone shows its code; the other side answers whoever scans it and agrees by itself.
pub fn show(w: &SampleWindow) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        return;
    };
    let Ok(port) = listener.local_addr().map(|a| a.port()) else {
        return;
    };
    let key = new_secret();
    let offer = PairOffer {
        host: "127.0.0.1".into(),
        port,
        secret: random_bytes(16),
        key: spki(&key.public_key()),
        app: "sample".into(),
        name: "Phone A".into(),
    };
    *OFFER.lock().unwrap_or_else(|e| e.into_inner()) = Some(offer.clone());
    let o2 = offer.clone();
    std::thread::spawn(move || {
        if let Ok((s, _)) = listener.accept() {
            if let Ok(mut r) = s.try_clone() {
                let mut w2 = s;
                if let Ok(mut p) =
                    pair_answer(&mut r, &mut w2, &o2, &key, "samplePhoneA01", "Phone A")
                {
                    let _ = p.confirm(true);
                }
            }
        }
    });
    if let Some((wd, ht, px)) = plenty_ui::qr::rgba(&offer.link(), 6) {
        w.set_qr(Image::from_rgba8(
            SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&px, wd, ht),
        ));
    }
    w.set_qr_title(word("plenty_sync_show_code").into());
    w.set_qr_label(word("plenty_sync_qr").into());
    w.set_qr_hint(fill("plenty_core_sync_qr_hint", &["Plenty sample"]).into());
    w.set_dialog(6);
}

/// Scans the code shown (as the camera would), and asks the person to check the six digits.
pub fn scan(w: &SampleWindow, st: &Rc<RefCell<State>>) {
    let Some(offer) = OFFER.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
        // no code shown on this phone: the camera, for another phone's code
        crate::system::scan_code(w);
        return;
    };
    let (tx, rx) = mpsc::channel::<bool>();
    *ANSWER.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    let weak = w.as_weak();
    std::thread::spawn(move || {
        let said = (|| -> Option<String> {
            let s = TcpStream::connect(("127.0.0.1", offer.port)).ok()?;
            let mut r = s.try_clone().ok()?;
            let mut out = s;
            let mut p = pair_ask(&mut r, &mut out, &offer, "samplePhoneB02", "Pixel 9a").ok()?;
            let (title, body, yes, no) = plenty_ui::settings::pair_check(&p.peer_name, &p.code);
            let weak2 = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(w) = weak2.upgrade() {
                    w.set_check_title(title.into());
                    w.set_check_body(body.into());
                    w.set_check_yes(yes.into());
                    w.set_check_no(no.into());
                    w.set_dialog(8);
                }
            });
            let ok = rx.recv().ok()?;
            let paired = p.confirm(ok).ok()?;
            Some(if paired {
                fill("plenty_sync_paired_with", &[&p.peer_name])
            } else {
                word("plenty_sync_not_paired").to_string()
            })
        })()
        .unwrap_or_else(|| word("plenty_sync_cant_connect").to_string());
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(w) = weak.upgrade() {
                w.set_message(said.into());
            }
        });
    });
    let st = st.clone();
    let weak = w.as_weak();
    w.on_check_answer(move |ok| {
        if let Some(tx) = ANSWER.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = tx.send(ok);
        }
        if ok {
            st.borrow_mut().paired.push("Phone A".into());
            if let Some(w) = weak.upgrade() {
                // back to Sync with your other phone, which now lists it
                st.borrow_mut().stack.pop();
                crate::show_settings(&w, &st.borrow());
            }
        }
    });
}
