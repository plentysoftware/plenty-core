//! The home server's own certificate, pinned (Plenty Core 0.35.0, SEC-09; Plenty Connect 0.36.0). A join link may
//! carry `t`, the SHA-256 fingerprint of the certificate the server shows at home (often one it made itself, which
//! no certificate authority signed). The phone keeps it with the join and, for that address only, takes a
//! certificate if and only if its SHA-256 matches: a self-made one is fine, anything else is refused, even one an
//! authority signed. Without a pin nothing changes. The box key is pinned the same way (`k`).
//!
//! The pins are kept for the whole process by host and port ([`set`], [`for_url`]), so the network piece
//! ([`crate::http::UreqHttp`]) finds them as it connects; the client sets them as it joins and as it starts.
//!
//! ```
//! use plenty_sync::pin;
//! let fp = "AB:".repeat(31) + "AB";
//! assert_eq!(pin::normalise(&fp).as_deref(), Some("ab".repeat(32).as_str()));
//! assert!(pin::normalise("not one").is_none());
//! pin::set("https://nas.example.org:8787", Some(&fp));
//! assert!(pin::for_url("https://NAS.example.org:8787/api/v1/hello").is_some());
//! assert!(pin::for_url("https://nas.example.org/api/v1/hello").is_none());
//! pin::set("https://nas.example.org:8787", None);
//! assert!(pin::for_url("https://nas.example.org:8787/").is_none());
//! ```

use std::collections::BTreeMap;
use std::sync::{LazyLock, RwLock};

use sha2::{Digest, Sha256};

use crate::net::parse_url;

static PINS: LazyLock<RwLock<BTreeMap<String, String>>> =
    LazyLock::new(|| RwLock::new(BTreeMap::new()));

/// A certificate's SHA-256 fingerprint as people copy it (colons or spaces, any case) as 64 lower-case hex
/// letters, or `None` if it isn't one. The same reading as Plenty Connect's `cert_fingerprint`.
pub fn normalise(given: &str) -> Option<String> {
    let hex: String = given
        .chars()
        .filter(|c| !matches!(c, ':' | ' '))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())).then_some(hex)
}

/// The SHA-256 fingerprint of a certificate (its DER bytes), as [`normalise`] gives it.
pub fn fingerprint(der: &[u8]) -> String {
    Sha256::digest(der)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `host:port` for an https address (port 443 when none is given), lower case; `None` for anything else.
fn key(url: &str) -> Option<String> {
    let u = parse_url(url)?;
    if u.scheme != "https" {
        return None;
    }
    Some(format!(
        "{}:{}",
        u.host.to_ascii_lowercase(),
        u.port.unwrap_or(443)
    ))
}

/// Pins (or, with `None` or a fingerprint that isn't one, unpins) the certificate for `address`'s host and port.
/// Only an https address can be pinned; plain http at home is protected by the box instead.
pub fn set(address: &str, fingerprint: Option<&str>) {
    let Some(k) = key(address) else { return };
    let Ok(mut pins) = PINS.write() else { return };
    match fingerprint.and_then(normalise) {
        Some(fp) => {
            pins.insert(k, fp);
        }
        None => {
            pins.remove(&k);
        }
    }
}

/// The pinned fingerprint for `url`'s host and port, if there is one.
pub fn for_url(url: &str) -> Option<String> {
    let k = key(url)?;
    PINS.read().ok()?.get(&k).cloned()
}

/// The pin for a host and port as the network sees them (`host` without brackets, any case).
pub fn for_host(host: &str, port: u16) -> Option<String> {
    let k = format!(
        "{}:{port}",
        host.trim_start_matches('[')
            .trim_end_matches(']')
            .to_ascii_lowercase()
    );
    PINS.read().ok()?.get(&k).cloned()
}

/// Whether a certificate (DER) is the one pinned: the check the network piece makes.
pub fn matches(pinned: &str, der: &[u8]) -> bool {
    normalise(pinned).is_some_and(|p| p == fingerprint(der))
}

/// The TLS check for a pinned address: the certificate's SHA-256 must be the pin (no authority needed), and the
/// handshake's signatures are checked as always, so only the holder of that certificate's key gets through.
#[cfg(feature = "http")]
#[derive(Debug)]
pub(crate) struct PinnedVerifier {
    pub(crate) pin: String,
    pub(crate) algorithms: rustls::crypto::WebPkiSupportedAlgorithms,
}

#[cfg(feature = "http")]
impl rustls::client::danger::ServerCertVerifier for PinnedVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        if matches(&self.pin, end_entity.as_ref()) {
            Ok(rustls::client::danger::ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// A connector for ureq that, for a pinned host and port, makes the TLS connection itself with
/// [`PinnedVerifier`]; every other address passes on to ureq's own TLS (the authorities, as before).
#[cfg(feature = "http")]
#[derive(Debug, Default)]
pub(crate) struct PinnedTls;

/// The TLS connection [`PinnedTls`] made.
#[cfg(feature = "http")]
pub(crate) struct PinnedTransport {
    buffers: ureq::unversioned::transport::LazyBuffers,
    stream: rustls::StreamOwned<
        rustls::ClientConnection,
        ureq::unversioned::transport::TransportAdapter,
    >,
}

#[cfg(feature = "http")]
impl std::fmt::Debug for PinnedTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PinnedTransport")
    }
}

#[cfg(feature = "http")]
fn tls_error(_: rustls::Error) -> ureq::Error {
    ureq::Error::Tls("the server's certificate isn't the one pinned at join")
}

#[cfg(feature = "http")]
impl<In: ureq::unversioned::transport::Transport> ureq::unversioned::transport::Connector<In>
    for PinnedTls
{
    type Out = ureq::unversioned::transport::Either<In, PinnedTransport>;

    // ring's provider without post-quantum key exchange, as http.rs's agents take it
    #[allow(deprecated)]
    fn connect(
        &self,
        details: &ureq::unversioned::transport::ConnectionDetails,
        chained: Option<In>,
    ) -> Result<Option<Self::Out>, ureq::Error> {
        use std::sync::Arc;
        use ureq::unversioned::transport::{Either, LazyBuffers, TransportAdapter};
        let Some(transport) = chained else {
            return Ok(None);
        };
        if !details.needs_tls() || transport.is_tls() {
            return Ok(Some(Either::A(transport)));
        }
        let host = details.uri.host().unwrap_or("");
        let port = details.uri.port_u16().unwrap_or(443);
        let Some(pin) = for_host(host, port) else {
            return Ok(Some(Either::A(transport)));
        };
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let verifier = PinnedVerifier {
            pin,
            algorithms: provider.signature_verification_algorithms,
        };
        let config = rustls::ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(rustls::ALL_VERSIONS)
            .map_err(tls_error)?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        let name = rustls::pki_types::ServerName::try_from(bare.to_string())
            .map_err(|_| ureq::Error::Tls("the server's name can't be used for TLS"))?;
        let mut conn = rustls::ClientConnection::new(Arc::new(config), name).map_err(tls_error)?;
        let mut sock = TransportAdapter::new(transport.boxed(), details.current_time.clone());
        sock.set_timeout(details.timeout);
        conn.complete_io(&mut sock).map_err(ureq::Error::Io)?;
        let buffers = LazyBuffers::new(
            details.config.input_buffer_size(),
            details.config.output_buffer_size(),
        );
        Ok(Some(Either::B(PinnedTransport {
            buffers,
            stream: rustls::StreamOwned { conn, sock },
        })))
    }
}

#[cfg(feature = "http")]
impl ureq::unversioned::transport::Transport for PinnedTransport {
    fn buffers(&mut self) -> &mut dyn ureq::unversioned::transport::Buffers {
        &mut self.buffers
    }

    fn transmit_output(
        &mut self,
        amount: usize,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<(), ureq::Error> {
        use std::io::Write;
        use ureq::unversioned::transport::Buffers;
        self.stream.get_mut().set_timeout(timeout);
        let output = self.buffers.output().get(..amount).unwrap_or(&[]);
        self.stream.write_all(output).map_err(ureq::Error::Io)
    }

    fn await_input(
        &mut self,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<bool, ureq::Error> {
        use std::io::Read;
        use ureq::unversioned::transport::Buffers;
        self.stream.get_mut().set_timeout(timeout);
        let input = self.buffers.input_append_buf();
        let amount = self.stream.read(input).map_err(ureq::Error::Io)?;
        self.buffers.input_appended(amount);
        Ok(amount > 0)
    }

    fn is_open(&mut self) -> bool {
        self.stream.get_mut().get_mut().is_open()
    }

    fn is_tls(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a made-up certificate's bytes: the pin is on the bytes' SHA-256, so any bytes stand in for one
    const MADE_UP: &[u8] = b"made-up certificate for nas.example.org";

    #[test]
    fn a_fingerprint_reads_as_people_copy_it() {
        let fp = fingerprint(MADE_UP);
        assert_eq!(fp.len(), 64);
        let upper_colons: String = fp
            .to_ascii_uppercase()
            .as_bytes()
            .chunks(2)
            .map(|c| String::from_utf8_lossy(c).to_string())
            .collect::<Vec<_>>()
            .join(":");
        assert_eq!(normalise(&upper_colons), Some(fp.clone()));
        let short = fp.get(..62).unwrap_or("");
        assert!(normalise(short).is_none());
        assert!(normalise(&format!("{short}zz")).is_none());
    }

    #[test]
    fn only_the_pinned_certificate_matches() {
        let fp = fingerprint(MADE_UP);
        assert!(matches(&fp, MADE_UP));
        assert!(!matches(&fp, b"another certificate"));
        assert!(!matches("not a pin", MADE_UP));
    }

    #[test]
    fn pins_are_kept_by_host_and_port_for_https_only() {
        let fp = fingerprint(MADE_UP);
        set("https://pin-test.example.org", Some(&fp));
        assert_eq!(for_host("pin-test.example.org", 443), Some(fp.clone()));
        assert_eq!(for_url("https://Pin-Test.example.org/api"), Some(fp));
        assert!(for_host("pin-test.example.org", 8443).is_none());
        set("http://192.168.1.20:8787", Some(&fingerprint(MADE_UP)));
        assert!(for_host("192.168.1.20", 8787).is_none());
        set("https://pin-test.example.org", Some("not one"));
        assert!(for_host("pin-test.example.org", 443).is_none());
        set("https://[fd00::9]:8787", Some(&fingerprint(MADE_UP)));
        assert!(for_host("[fd00::9]", 8787).is_some());
        set("https://[fd00::9]:8787", None);
    }

    #[cfg(feature = "http")]
    #[test]
    #[allow(deprecated)]
    fn the_verifier_takes_the_pinned_certificate_and_nothing_else() {
        use rustls::client::danger::ServerCertVerifier;
        use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
        let v = PinnedVerifier {
            pin: fingerprint(MADE_UP),
            algorithms: rustls::crypto::ring::default_provider().signature_verification_algorithms,
        };
        let name = ServerName::try_from("nas.example.org")
            .unwrap_or_else(|_| ServerName::IpAddress(std::net::Ipv4Addr::LOCALHOST.into()));
        let now = UnixTime::now();
        let good = CertificateDer::from(MADE_UP.to_vec());
        assert!(v.verify_server_cert(&good, &[], &name, &[], now).is_ok());
        let bad = CertificateDer::from(b"someone else's certificate".to_vec());
        assert!(v.verify_server_cert(&bad, &[], &name, &[], now).is_err());
        assert!(!v.supported_verify_schemes().is_empty());
    }
}
