//! The network, as a trait so tests (and any other shell) can bring their own. [`UreqHttp`] is the real one: ureq
//! with rustls (ring), no redirects followed, the phone's timeouts.

use std::io::{Read, Write};
use std::time::Duration;

/// How long to wait for the home address before trying away (protocol.md: about 2 seconds).
pub const HOME_TIMEOUT: Duration = Duration::from_secs(2);
/// How long to wait for an away address, or the only one.
pub const AWAY_TIMEOUT: Duration = Duration::from_secs(10);
/// How long an answer may pause.
pub const READ_TIMEOUT: Duration = Duration::from_secs(60);
/// The biggest answer kept in memory, so a bad answer can't fill the phone's memory.
pub const MAX_ANSWER: u64 = 256 * 1024 * 1024;

/// What's sent.
pub enum Body<'a> {
    /// Bytes in memory (empty: no body).
    Bytes(&'a [u8]),
    /// A stream of exactly this many bytes.
    Stream(&'a mut (dyn Read + Send), u64),
}

/// One request.
pub struct Request<'a> {
    /// GET, POST, PUT, DELETE...
    pub method: &'a str,
    /// The whole address.
    pub url: String,
    /// Headers to send.
    pub headers: Vec<(&'static str, String)>,
    /// The body.
    pub body: Body<'a>,
    /// How long to wait for the connection.
    pub connect_timeout: Duration,
}

/// One answer.
#[derive(Debug, Clone, Default)]
pub struct Response {
    /// The HTTP status.
    pub status: u16,
    /// The `X-Plenty-Box` header, if any.
    pub box_header: Option<String>,
    /// What `Content-Length` said, if anything.
    pub length: Option<u64>,
    /// The body (empty when it went into the sink).
    pub body: Vec<u8>,
    /// Bytes written to the sink.
    pub streamed: u64,
}

/// Couldn't get an answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NetError {
    /// Nothing answered (no connection, timed out, refused, TLS failed).
    #[error("the server couldn't be reached")]
    Unreachable,
    /// The answer was bigger than [MAX_ANSWER] (or than it said).
    #[error("the answer was too big")]
    TooBig,
    /// Writing the answer to the sink failed.
    #[error("the answer couldn't be saved")]
    Sink,
    /// The answer stopped part of the way after some of it went into the sink.
    #[error("the answer stopped part of the way")]
    Broken,
}

/// The network.
pub trait Http: Send + Sync {
    /// Sends a request. With a `sink`, a 2xx answer's body is streamed into it (checked against its length);
    /// any other answer is kept in `body`.
    fn send(
        &self,
        request: Request<'_>,
        sink: Option<&mut dyn Write>,
    ) -> Result<Response, NetError>;
}

/// The real network.
#[cfg(feature = "http")]
pub struct UreqHttp {
    home: ureq::Agent,
    away: ureq::Agent,
}

#[cfg(feature = "http")]
impl Default for UreqHttp {
    fn default() -> Self {
        UreqHttp::new()
    }
}

#[cfg(feature = "http")]
impl UreqHttp {
    /// The network with the phone's timeouts.
    pub fn new() -> UreqHttp {
        UreqHttp {
            home: agent(HOME_TIMEOUT),
            away: agent(AWAY_TIMEOUT),
        }
    }
}

#[cfg(feature = "http")]
// rustls marks ring as lacking post-quantum key exchange; ring is kept because it builds for Android without
// cmake (aws-lc-rs needs it). Decision in docs/STATUS.md (13 December 2026).
#[allow(deprecated)]
fn agent(connect: Duration) -> ureq::Agent {
    use std::sync::Arc;
    use ureq::tls::{TlsConfig, TlsProvider};
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_connect(Some(connect))
        .timeout_recv_response(Some(READ_TIMEOUT))
        .timeout_per_read(Some(READ_TIMEOUT))
        .user_agent("Plenty")
        .tls_config(tls)
        .build()
        .into()
}

#[cfg(feature = "http")]
impl Http for UreqHttp {
    fn send(
        &self,
        request: Request<'_>,
        sink: Option<&mut dyn Write>,
    ) -> Result<Response, NetError> {
        let agent = if request.connect_timeout <= HOME_TIMEOUT {
            &self.home
        } else {
            &self.away
        };
        let mut b = ureq::http::Request::builder()
            .method(request.method)
            .uri(&request.url);
        for (k, v) in &request.headers {
            b = b.header(*k, v.as_str());
        }
        let sent = match request.body {
            Body::Bytes(bytes) => {
                let req = b.body(bytes.to_vec()).map_err(|_| NetError::Unreachable)?;
                agent.run(req)
            }
            Body::Stream(reader, len) => {
                let req = b
                    .header("Content-Length", len.to_string())
                    .body(ureq::SendBody::from_reader(reader))
                    .map_err(|_| NetError::Unreachable)?;
                agent.run(req)
            }
        };
        let mut resp = sent.map_err(|_| NetError::Unreachable)?;
        let status = resp.status().as_u16();
        let header = |n: &str| {
            resp.headers()
                .get(n)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };
        let box_header = header("x-plenty-box");
        let length = header("content-length").and_then(|v| v.trim().parse::<u64>().ok());
        let mut out = Response {
            status,
            box_header,
            length,
            ..Response::default()
        };
        match sink {
            Some(sink) if (200..300).contains(&status) => {
                let mut reader = resp.body_mut().with_config().limit(u64::MAX).reader();
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    let n = match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => {
                            return Err(if out.streamed > 0 {
                                NetError::Broken
                            } else {
                                NetError::Unreachable
                            })
                        }
                    };
                    sink.write_all(buf.get(..n).unwrap_or(&[]))
                        .map_err(|_| NetError::Sink)?;
                    out.streamed += n as u64;
                    if length.is_some_and(|l| out.streamed > l) {
                        return Err(NetError::TooBig);
                    }
                }
                sink.flush().map_err(|_| NetError::Sink)?;
            }
            _ => {
                out.body = resp
                    .body_mut()
                    .with_config()
                    .limit(MAX_ANSWER)
                    .read_to_vec()
                    .map_err(|e| match e {
                        ureq::Error::BodyExceedsLimit(_) => NetError::TooBig,
                        _ => NetError::Unreachable,
                    })?;
            }
        }
        Ok(out)
    }
}
