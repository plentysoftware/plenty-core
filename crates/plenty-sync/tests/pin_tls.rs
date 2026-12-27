//! The home server's own certificate, pinned (Plenty Core 0.35.0, SEC-09), over a real TLS connection on this
//! computer: a made-up self-signed certificate (`tests/fixtures/made-up-home-cert.der`, for nas.example.org, made
//! only for this test) is taken when it's the one pinned, and refused when another is pinned or none is (no
//! authority signed it). The join keeps the link's `t` and pins it again at a cold start.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

use plenty_sync::http::{Body, Http, Request, UreqHttp};
use plenty_sync::pin;

const CERT: &[u8] = include_bytes!("fixtures/made-up-home-cert.der");
const KEY: &[u8] = include_bytes!("fixtures/made-up-home-key.der");

/// A home server on this computer that answers `ok` to every request, over TLS with the made-up certificate.
// ring's provider without post-quantum key exchange, as plenty-sync's agents take it
#[allow(deprecated)]
fn home_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(rustls::ALL_VERSIONS)
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![rustls::pki_types::CertificateDer::from(CERT.to_vec())],
            rustls::pki_types::PrivateKeyDer::Pkcs8(KEY.to_vec().into()),
        )
        .unwrap();
    let config = Arc::new(config);
    std::thread::spawn(move || {
        for tcp in listener.incoming().flatten() {
            let _ = tcp.set_read_timeout(Some(Duration::from_secs(5)));
            let Ok(conn) = rustls::ServerConnection::new(config.clone()) else {
                continue;
            };
            let mut tls = rustls::StreamOwned::new(conn, tcp);
            let mut got = Vec::new();
            let mut buf = [0u8; 1024];
            while !got.windows(4).any(|w| w == b"\r\n\r\n") {
                match tls.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => got.extend_from_slice(&buf[..n]),
                }
            }
            if got.windows(4).any(|w| w == b"\r\n\r\n") {
                let _ = tls.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                );
                let _ = tls.flush();
            }
        }
    });
    format!("https://127.0.0.1:{port}")
}

fn get(http: &UreqHttp, url: &str) -> Result<Vec<u8>, plenty_sync::http::NetError> {
    http.send(
        Request {
            method: "GET",
            url: format!("{url}/api/v1/hello"),
            headers: Vec::new(),
            body: Body::Bytes(&[]),
            connect_timeout: Duration::from_secs(5),
        },
        None,
    )
    .map(|r| r.body)
}

#[test]
fn the_pinned_home_certificate_is_taken_and_no_other() {
    let home = home_server();
    let http = UreqHttp::new();
    // no pin: a self-made certificate isn't trusted, as before
    assert!(get(&http, &home).is_err(), "no pin, no authority: refused");
    // pinned to it: taken, though no authority signed it
    pin::set(&home, Some(&pin::fingerprint(CERT)));
    assert_eq!(get(&http, &home).unwrap(), b"ok");
    // pinned to another certificate: refused
    pin::set(&home, Some(&"0f".repeat(32)));
    assert!(get(&http, &home).is_err(), "another certificate pinned");
    pin::set(&home, None);
    assert!(get(&http, &home).is_err(), "pin taken off");
}

#[test]
fn a_join_keeps_the_links_certificate_and_pins_it_again_at_start() {
    use plenty_sync::fake::{client_kept, FakeServer, MemLedger, TestClock};
    use plenty_sync::link::JoinLink;
    let server = FakeServer::new("Alex");
    let invite = server.invite();
    let fp = pin::fingerprint(CERT);
    let link = JoinLink::parse(&format!(
        "plentyconnect://join?s={}&c={}&h=https%3A%2F%2Fnas.example.org%3A8787&t={fp}",
        invite.server_id, invite.code
    ))
    .unwrap();
    assert_eq!(link.home_cert.as_deref(), Some(fp.as_str()));
    let ledger = Arc::new(MemLedger::default());
    let clock = Arc::new(TestClock::default());
    let c = client_kept(&server, "notes", "phone1", clock.clone(), ledger.clone());
    c.join(&link, "Alex's phone", None).unwrap();
    assert_eq!(c.home_cert(), Some(fp.clone()));
    // a cold start reads the pin back from the ledger
    drop(c);
    let again = client_kept(&server, "notes", "phone1", clock, ledger);
    assert_eq!(again.home_cert(), Some(fp));
}
