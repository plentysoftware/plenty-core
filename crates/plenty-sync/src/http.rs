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
    /// Where a redirect points (`Location`), if anything (Plenty Core 0.20.0's `recorder-core`: FUTO's models
    /// download through a redirect).
    pub location: Option<String>,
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
    use ureq::unversioned::transport::Connector;
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        // WebDAV's PROPFIND, MKCOL, MOVE and COPY (ureq refuses any method outside HTTP's own nine by default)
        .allow_non_standard_methods(true)
        .timeout_connect(Some(connect))
        .timeout_recv_response(Some(READ_TIMEOUT))
        .timeout_per_read(Some(READ_TIMEOUT))
        .user_agent("Plenty")
        .tls_config(tls)
        // the household's own Plenty Connect never goes through a proxy (Declan's answer P4)
        .proxy(None)
        .build();
    // Plenty Core 0.35.0 (SEC-09): a pinned home address gets its TLS from crate::pin (its own certificate, matched
    // by SHA-256); every other address ureq's own, checked against the authorities as before
    let connector = ()
        .chain(ureq::unversioned::transport::TcpConnector::default())
        .chain(crate::pin::PinnedTls)
        .chain(ureq::unversioned::transport::RustlsConnector::default());
    ureq::Agent::with_parts(
        config,
        connector,
        ureq::unversioned::resolver::DefaultResolver::default(),
    )
}

#[cfg(feature = "http")]
impl Http for UreqHttp {
    fn send(
        &self,
        request: Request<'_>,
        sink: Option<&mut dyn Write>,
    ) -> Result<Response, NetError> {
        // offline mode stops Plenty Connect too (crate::outside)
        if !crate::outside::may_reach_home() {
            return Err(NetError::Unreachable);
        }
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
        let location = header("location");
        let mut out = Response {
            status,
            box_header,
            length,
            location,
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

/// Fetches `url` (https only) and gives its body, up to `max_bytes` (Plenty Core 0.10.1, for an app's own fetches:
/// Calculator's currency rates, later Weather and Fuel Prices). Up to 3 redirects, each https; the same TLS as
/// Plenty Connect. The problem, in plain words, when it can't.
#[cfg(feature = "http")]
#[allow(deprecated)]
pub fn fetch(url: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    use std::sync::Arc;
    use ureq::tls::{TlsConfig, TlsProvider};
    if !url.starts_with("https://") {
        return Err("Only secure (https) addresses are fetched.".into());
    }
    if !crate::outside::may_go(url) {
        return Err(crate::outside::OFFLINE_WORDS.into());
    }
    let proxy = outside_proxy();
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(3)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .timeout_per_read(Some(Duration::from_secs(20)))
        .user_agent("Plenty")
        .tls_config(tls)
        .proxy(proxy)
        .build()
        .into();
    let response = agent
        .get(url)
        .call()
        .map_err(|_| "Couldn't reach it. Check the phone is online.".to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "It answered with a problem ({}).",
            response.status().as_u16()
        ));
    }
    let mut body = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(max_bytes + 1)
        .read_to_end(&mut body)
        .map_err(|_| "The answer was cut short.".to_string())?;
    if body.len() as u64 > max_bytes {
        return Err("The answer was too big.".into());
    }
    Ok(body)
}

/// The limits on an app's own fetch ([`fetch_limited`]): Plenty Weather's are [`FetchLimits::WEATHER`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FetchLimits {
    /// To connect: every address of the host tried side by side (IPv6 and IPv4 in turn, a quarter of a second
    /// apart), the first to answer kept.
    pub connect: Duration,
    /// For everything, from the look-up to the last byte of the answer, redirects included: the hard limit.
    pub total: Duration,
    /// The biggest answer taken.
    pub max_bytes: u64,
}

impl FetchLimits {
    /// Plenty Weather's (handover §8): 6 s to connect, 15 s for everything, 4 MB.
    pub const WEATHER: FetchLimits = FetchLimits {
        connect: Duration::from_secs(6),
        total: Duration::from_secs(15),
        max_bytes: 4 * 1024 * 1024,
    };
}

/// Why an app's own fetch failed (each in plain words). Kept apart so an app can say which, as Weather's
/// connection check does.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FetchError {
    /// Not an https address (or a redirect to one that isn't).
    #[error("Only secure (https) addresses are fetched.")]
    NotHttps,
    /// Nothing answered.
    #[error("Couldn't reach it. Check the phone is online.")]
    Unreachable,
    /// The limit on the whole fetch ran out.
    #[error("It took too long to answer.")]
    TooLong,
    /// It answered with a problem (the HTTP status).
    #[error("It answered with a problem ({0}).")]
    Status(u16),
    /// The answer was bigger than the limit.
    #[error("The answer was too big.")]
    TooBig,
    /// The answer stopped part of the way.
    #[error("The answer was cut short.")]
    CutShort,
    /// The address is on a home or private network ([`fetch_outside`], Plenty Core 0.35.0, WALLET-02): something
    /// from outside (a pass, a feed, a subscribed calendar, a link) never reaches into the household's own network.
    #[error("That address is on a home network, so it wasn't fetched.")]
    Local,
}

/// Connects the way [`crate::socket::race`] does, for ureq (its own tries each address in turn).
#[cfg(feature = "http")]
#[derive(Debug)]
struct Racing {
    connect: Duration,
}

#[cfg(feature = "http")]
impl<In: ureq::unversioned::transport::Transport> ureq::unversioned::transport::Connector<In>
    for Racing
{
    type Out = ureq::unversioned::transport::Either<In, Raced>;

    fn connect(
        &self,
        details: &ureq::unversioned::transport::ConnectionDetails,
        chained: Option<In>,
    ) -> Result<Option<Self::Out>, ureq::Error> {
        use ureq::unversioned::transport::{Either, LazyBuffers};
        if let Some(c) = chained {
            return Ok(Some(Either::A(c)));
        }
        let addrs: Vec<std::net::SocketAddr> = details.addrs.iter().copied().collect();
        let stream = crate::socket::race(&addrs, self.connect).map_err(|e| {
            ureq::Error::Io(std::io::Error::new(
                match e {
                    crate::socket::SocketError::TimedOut => std::io::ErrorKind::TimedOut,
                    _ => std::io::ErrorKind::ConnectionRefused,
                },
                e.to_string(),
            ))
        })?;
        let _ = stream.set_nodelay(true);
        let buffers = LazyBuffers::new(
            details.config.input_buffer_size(),
            details.config.output_buffer_size(),
        );
        Ok(Some(Either::B(Raced { stream, buffers })))
    }
}

/// The raced connection as ureq's transport (ureq keeps its own TCP transport private).
#[cfg(feature = "http")]
#[derive(Debug)]
struct Raced {
    stream: std::net::TcpStream,
    buffers: ureq::unversioned::transport::LazyBuffers,
}

#[cfg(feature = "http")]
fn timed(e: std::io::Error, reason: ureq::Timeout) -> ureq::Error {
    match e.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => {
            ureq::Error::Timeout(reason)
        }
        _ => ureq::Error::Io(e),
    }
}

#[cfg(feature = "http")]
impl ureq::unversioned::transport::Transport for Raced {
    fn buffers(&mut self) -> &mut dyn ureq::unversioned::transport::Buffers {
        &mut self.buffers
    }

    fn transmit_output(
        &mut self,
        amount: usize,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<(), ureq::Error> {
        use ureq::unversioned::transport::Buffers;
        let t = timeout.for_write();
        if t.after.is_zero() {
            return Err(ureq::Error::Timeout(t.reason));
        }
        let _ = self.stream.set_write_timeout(t.not_zero().map(|d| *d));
        let out = self.buffers.output().get(..amount).unwrap_or(&[]);
        (&self.stream)
            .write_all(out)
            .map_err(|e| timed(e, t.reason))
    }

    fn await_input(
        &mut self,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<bool, ureq::Error> {
        use ureq::unversioned::transport::Buffers;
        let t = timeout.for_read();
        if t.after.is_zero() {
            return Err(ureq::Error::Timeout(t.reason));
        }
        let _ = self.stream.set_read_timeout(t.not_zero().map(|d| *d));
        loop {
            match (&self.stream).read(self.buffers.input_append_buf()) {
                Ok(n) => {
                    self.buffers.input_appended(n);
                    return Ok(n > 0);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(timed(e, t.reason)),
            }
        }
    }

    fn is_open(&mut self) -> bool {
        if self.stream.set_nonblocking(true).is_err() {
            return false;
        }
        let mut b = [0u8; 1];
        let open = matches!((&self.stream).read(&mut b), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock);
        open && self.stream.set_nonblocking(false).is_ok()
    }
}

/// Fetches `url` with a GET under hard `limits` (Plenty Core, branch `weather-core`, for Plenty Weather and any app's
/// own fetches): https only, redirects too (up to 3); the host's addresses raced, IPv6 and IPv4 in turn; a limit on
/// connecting and one on the whole fetch, answer included; a size limit. `headers` go with it (a User-Agent naming the
/// app, as OpenStreetMap's tile policy asks). The same TLS as Plenty Connect.
#[cfg(feature = "http")]
pub fn fetch_limited(
    url: &str,
    limits: FetchLimits,
    headers: &[(&str, &str)],
) -> Result<Vec<u8>, FetchError> {
    let response = limited_call(url, limits, headers, 3, false, false)?;
    if !response.status().is_success() {
        return Err(FetchError::Status(response.status().as_u16()));
    }
    read_limited(response, limits)
}

/// One step of a fetch that doesn't follow redirects ([`fetch_step`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The address sent somewhere else: the next address, made whole (https only; anything else is refused).
    Redirect(String),
    /// The answer.
    Page(Vec<u8>),
}

/// As [`fetch_limited`], but a redirect is handed back instead of followed (Plenty Core, branch `weather-core2`, for
/// Plenty Weather's short map links, whose spot is often in the address they lead to rather than in the page): the
/// caller looks at each address and decides whether to go on.
#[cfg(feature = "http")]
pub fn fetch_step(
    url: &str,
    limits: FetchLimits,
    headers: &[(&str, &str)],
) -> Result<Step, FetchError> {
    let response = limited_call(url, limits, headers, 0, false, false)?;
    let status = response.status().as_u16();
    if (300..400).contains(&status) {
        let next = response
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .and_then(|loc| resolve(url, loc))
            .ok_or(FetchError::NotHttps)?;
        return Ok(Step::Redirect(next));
    }
    if !response.status().is_success() {
        return Err(FetchError::Status(status));
    }
    read_limited(response, limits).map(Step::Page)
}

/// One step of a page fetch ([`fetch_hop`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hop {
    /// The address sent somewhere else: its `Location` exactly as given (maybe relative, maybe plain http). The
    /// caller makes it whole and decides whether the next hop is safe; nothing is followed here.
    Redirect(String),
    /// The answer, with its content type as the server named it ("" when it didn't).
    Page {
        /// What came back.
        body: Vec<u8>,
        /// The `Content-Type` header ("text/html; charset=utf-8").
        content_type: String,
    },
}

/// The host of an `http://` or `https://` address, lower case, without its port or IPv6 brackets ("" when there's
/// none).
///
/// ```
/// use plenty_sync::http::host_of;
/// assert_eq!(host_of("http://NAS.local:8080/x?y"), "nas.local");
/// assert_eq!(host_of("https://[fd00::1]:443/"), "fd00::1");
/// assert_eq!(host_of("http://user@192.168.1.5/"), "192.168.1.5");
/// assert_eq!(host_of("mailto:x"), "");
/// ```
pub fn host_of(url: &str) -> String {
    let lower = url.trim().to_lowercase();
    let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    else {
        return String::new();
    };
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit_once('@').map_or(auth, |(_, h)| h);
    if let Some(v6) = auth.strip_prefix('[') {
        return v6.split(']').next().unwrap_or("").to_string();
    }
    auth.split(':').next().unwrap_or("").to_string()
}

/// One hop of a page fetch for an app that reads a page the person gave it (Plenty Core, branch `warranty-core`, for
/// Plenty Warranty's Find my product): https, or plain http only to `plain_http_host`, the one home address the
/// person typed themselves (the app checks it's on their own network before asking). A redirect is handed back,
/// never followed, so the app checks every hop; the answer comes with its content type (the page's character set,
/// or a picture's kind). The same limits, racing and TLS as [`fetch_limited`].
#[cfg(feature = "http")]
pub fn fetch_hop(
    url: &str,
    limits: FetchLimits,
    headers: &[(&str, &str)],
    plain_http_host: Option<&str>,
) -> Result<Hop, FetchError> {
    let plain = url
        .trim()
        .get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("http://"));
    let allowed = plain_http_host
        .map(|h| {
            h.trim()
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_lowercase()
        })
        .filter(|h| !h.is_empty());
    if plain && allowed.as_deref() != Some(host_of(url).as_str()) {
        return Err(FetchError::NotHttps);
    }
    let response = limited_call(url.trim(), limits, headers, 0, plain, false)?;
    let status = response.status().as_u16();
    if (300..400).contains(&status) {
        let next = response
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .ok_or(FetchError::Status(status))?;
        return Ok(Hop::Redirect(next));
    }
    if !response.status().is_success() {
        return Err(FetchError::Status(status));
    }
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    read_limited(response, limits).map(|body| Hop::Page { body, content_type })
}

/// One answer of a feed check (Plenty Core, branch `news-core`, for Plenty News' polite checks, handover §8.1):
/// the status with the headers a conditional request needs. Problem statuses are answers here, not errors, so the
/// app can honour `Retry-After` and back off; only a failed connection is an error.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    /// The status (200, 304, 301, 429…).
    pub status: u16,
    /// `Location`, exactly as given, for a redirect (never followed here).
    pub location: Option<String>,
    /// The body, for a 2xx answer only.
    pub body: Vec<u8>,
    /// `Content-Type` ("" when not named).
    pub content_type: String,
    /// `ETag`, to send back as `If-None-Match`.
    pub etag: Option<String>,
    /// `Last-Modified`, to send back as `If-Modified-Since`.
    pub last_modified: Option<String>,
    /// `Retry-After` in seconds, when given as seconds.
    pub retry_after: Option<i64>,
}

impl Answer {
    /// A permanent move (301 or 308).
    pub fn permanent(&self) -> bool {
        matches!(self.status, 301 | 308)
    }

    /// 304: nothing new since the `ETag` or `Last-Modified` sent.
    pub fn not_modified(&self) -> bool {
        self.status == 304
    }
}

/// `Retry-After` in seconds (`"120"`); None for the date form or anything else, so the caller waits its own time.
///
/// ```
/// use plenty_sync::http::retry_after_secs;
/// assert_eq!(retry_after_secs(" 120 "), Some(120));
/// assert_eq!(retry_after_secs("Wed, 21 Oct 2026 07:28:00 GMT"), None);
/// ```
pub fn retry_after_secs(value: &str) -> Option<i64> {
    let v = value.trim();
    (!v.is_empty() && v.chars().all(|c| c.is_ascii_digit()))
        .then(|| v.parse().ok())
        .flatten()
}

/// One hop of a feed check: https, or plain http only to `plain_http_host` (Plenty News passes the feed's own host
/// while "Feeds without a locked connection" is on, answer N1, or the home address typed by hand). Send
/// `If-None-Match` and `If-Modified-Since` in `headers`; a 304 comes back as an answer. The same limits, racing and
/// TLS as [`fetch_hop`].
#[cfg(feature = "http")]
pub fn fetch_answer(
    url: &str,
    limits: FetchLimits,
    headers: &[(&str, &str)],
    plain_http_host: Option<&str>,
) -> Result<Answer, FetchError> {
    let plain = url
        .trim()
        .get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("http://"));
    let allowed = plain_http_host
        .map(|h| {
            h.trim()
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_lowercase()
        })
        .filter(|h| !h.is_empty());
    if plain && allowed.as_deref() != Some(host_of(url).as_str()) {
        return Err(FetchError::NotHttps);
    }
    let response = limited_call(url.trim(), limits, headers, 0, plain, false)?;
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let mut answer = Answer {
        status: response.status().as_u16(),
        location: header("location"),
        body: Vec::new(),
        content_type: header("content-type").unwrap_or_default(),
        etag: header("etag"),
        last_modified: header("last-modified"),
        retry_after: header("retry-after").and_then(|v| retry_after_secs(&v)),
    };
    if response.status().is_success() {
        answer.body = read_limited(response, limits)?;
    }
    Ok(answer)
}

/// A redirect's `Location` made whole against the address it came from; None when it doesn't lead to https.
///
/// ```
/// use plenty_sync::http::resolve;
/// let base = "https://maps.app.goo.gl/abc";
/// assert_eq!(resolve(base, "https://www.google.com/maps/place/x").as_deref(), Some("https://www.google.com/maps/place/x"));
/// assert_eq!(resolve(base, "/maps?q=1").as_deref(), Some("https://maps.app.goo.gl/maps?q=1"));
/// assert_eq!(resolve(base, "//goo.gl/x").as_deref(), Some("https://goo.gl/x"));
/// assert_eq!(resolve(base, "http://example.com/"), None);
/// ```
pub fn resolve(base: &str, location: &str) -> Option<String> {
    let loc = location.trim();
    if loc
        .get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
    {
        return Some(loc.to_string());
    }
    if let Some(rest) = loc.strip_prefix("//") {
        return Some(format!("https://{rest}"));
    }
    if loc.contains("://") {
        return None;
    }
    let rest = base.strip_prefix("https://")?;
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .filter(|h| !h.is_empty())?;
    if loc.starts_with('/') {
        Some(format!("https://{host}{loc}"))
    } else {
        let path = rest.get(host.len()..).unwrap_or("");
        let path = path.split(['?', '#']).next().unwrap_or("");
        let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
        Some(format!("https://{host}{dir}/{loc}"))
    }
}

#[cfg(feature = "http")]
#[allow(deprecated)]
fn limited_call(
    url: &str,
    limits: FetchLimits,
    headers: &[(&str, &str)],
    redirects: u32,
    plain_http: bool,
    outside_only: bool,
) -> Result<ureq::http::Response<ureq::Body>, FetchError> {
    use std::sync::Arc;
    use ureq::tls::{TlsConfig, TlsProvider};
    use ureq::unversioned::resolver::DefaultResolver;
    use ureq::unversioned::transport::{Connector, RustlsConnector};
    let secure = url
        .get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case("https://"));
    // plain http only when fetch_hop allowed it (the one home address typed), and never followed anywhere
    if !secure && !plain_http {
        return Err(FetchError::NotHttps);
    }
    // offline mode: nothing goes out (the app says why with outside::offline); else noted for What this app sent
    // never a local address (WALLET-02): a name or number on a home network is refused before anything goes
    if outside_only && crate::net::is_local(&host_of(url)) {
        return Err(FetchError::Local);
    }
    if !crate::outside::may_go(url) {
        return Err(FetchError::Unreachable);
    }
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    let config = ureq::Agent::config_builder()
        .https_only(secure)
        .max_redirects(if secure { redirects } else { 0 })
        .http_status_as_error(false)
        .timeout_global(Some(limits.total))
        .timeout_connect(Some(limits.connect))
        .user_agent("Plenty")
        .tls_config(tls)
        .proxy(outside_proxy())
        .build();
    // a SOCKS or CONNECT proxy, when one is set, makes the connection; else ours races the addresses
    let connector = ()
        .chain(ureq::unversioned::transport::SocksConnector::default())
        .chain(ureq::unversioned::transport::ConnectProxyConnector::default())
        .chain(Racing {
            connect: limits.connect,
        })
        .chain(RustlsConnector::default());
    let resolver = OutsideOnly {
        on: outside_only,
        proxy_host: crate::outside::proxy()
            .map(|p| host_of(&p.replacen("socks5h://", "http://", 1)))
            .filter(|h| !h.is_empty()),
        inner: DefaultResolver::default(),
    };
    let agent = ureq::Agent::with_parts(config, connector, resolver);
    let mut req = agent.get(url);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    req.call().map_err(|e| match e {
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::PermissionDenied && outside_only => {
            FetchError::Local
        }
        ureq::Error::Timeout(_) => FetchError::TooLong,
        ureq::Error::RequireHttpsOnly(_) => FetchError::NotHttps,
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::TimedOut => FetchError::TooLong,
        _ => FetchError::Unreachable,
    })
}

/// The name lookup for [`fetch_outside`]: every address a name has must be out on the internet (`net::is_public_ip`:
/// never a home or private network, and since Plenty Core 0.35.3 never `0.0.0.0`, multicast or the other addresses
/// that aren't anyone's), each hop and each redirect, as it's looked up for the connection itself (so a name can't
/// answer one way to a check and another to the connection). The proxy's own address is looked up as always.
#[cfg(feature = "http")]
#[derive(Debug)]
struct OutsideOnly {
    on: bool,
    proxy_host: Option<String>,
    inner: ureq::unversioned::resolver::DefaultResolver,
}

#[cfg(feature = "http")]
impl ureq::unversioned::resolver::Resolver for OutsideOnly {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        let found = self.inner.resolve(uri, config, timeout)?;
        let host = uri
            .host()
            .unwrap_or("")
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_ascii_lowercase();
        let is_proxy = self.proxy_host.as_deref() == Some(host.as_str());
        if self.on && !is_proxy && found.iter().any(|a| !crate::net::is_public_ip(a.ip())) {
            return Err(ureq::Error::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "a home network address",
            )));
        }
        Ok(found)
    }
}

/// Fetches something from outside that the person didn't type as a home address (Plenty Core 0.35.0, WALLET-02):
/// a pass's update address, a feed, a subscribed calendar, a link check. As [`fetch_limited`] (https only, up to 3
/// redirects, the limits, offline mode and the proxy), and never a local address: a name or number on a home or
/// private network, or a name that leads to one (at any hop), is refused with [`FetchError::Local`].
///
/// ```
/// use plenty_sync::http::{fetch_outside, FetchError, FetchLimits};
/// assert_eq!(fetch_outside("https://192.168.1.20/pass", FetchLimits::WEATHER, &[]), Err(FetchError::Local));
/// ```
#[cfg(feature = "http")]
pub fn fetch_outside(
    url: &str,
    limits: FetchLimits,
    headers: &[(&str, &str)],
) -> Result<Vec<u8>, FetchError> {
    let response = limited_call(url, limits, headers, 3, false, true)?;
    if !response.status().is_success() {
        return Err(FetchError::Status(response.status().as_u16()));
    }
    read_limited(response, limits)
}

/// One hop of an outside fetch that doesn't follow redirects (Plenty Core 0.35.3, for Talk's link previews,
/// `plenty_shell::net::preview`): as [`fetch_outside`] (https only, never a local address, at the look-up too; offline
/// mode and the proxy), but a redirect is handed back exactly as given, so the caller checks every next address
/// itself. With `first_part`, a longer answer is cut at `limits.max_bytes` instead of refused (a page's head is
/// enough for its preview); without it, a longer answer is [`FetchError::TooBig`].
///
/// ```
/// use plenty_sync::http::{fetch_outside_hop, FetchError, FetchLimits};
/// assert_eq!(fetch_outside_hop("https://10.0.0.1/", FetchLimits::WEATHER, &[], true), Err(FetchError::Local));
/// ```
#[cfg(feature = "http")]
pub fn fetch_outside_hop(
    url: &str,
    limits: FetchLimits,
    headers: &[(&str, &str)],
    first_part: bool,
) -> Result<Hop, FetchError> {
    let response = limited_call(url.trim(), limits, headers, 0, false, true)?;
    let status = response.status().as_u16();
    if (300..400).contains(&status) {
        let next = response
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .ok_or(FetchError::Status(status))?;
        return Ok(Hop::Redirect(next));
    }
    if !response.status().is_success() {
        return Err(FetchError::Status(status));
    }
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let body = if first_part {
        read_first(response, limits)?
    } else {
        read_limited(response, limits)?
    };
    Ok(Hop::Page { body, content_type })
}

/// The first `limits.max_bytes` of an answer, the rest left unread.
#[cfg(feature = "http")]
fn read_first(
    response: ureq::http::Response<ureq::Body>,
    limits: FetchLimits,
) -> Result<Vec<u8>, FetchError> {
    use std::io::Read;
    let mut body = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(limits.max_bytes)
        .read_to_end(&mut body)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::TimedOut
                || e.to_string().to_lowercase().contains("timeout")
            {
                FetchError::TooLong
            } else {
                FetchError::CutShort
            }
        })?;
    Ok(body)
}

/// The proxy for outside fetches ([`crate::outside`]), as ureq takes it.
#[cfg(feature = "http")]
fn outside_proxy() -> Option<ureq::Proxy> {
    crate::outside::proxy().and_then(|p| ureq::Proxy::new(&p).ok())
}

#[cfg(feature = "http")]
fn read_limited(
    response: ureq::http::Response<ureq::Body>,
    limits: FetchLimits,
) -> Result<Vec<u8>, FetchError> {
    use std::io::Read;
    if let Some(n) = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
    {
        if n > limits.max_bytes {
            return Err(FetchError::TooBig);
        }
    }
    let mut body = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(limits.max_bytes + 1)
        .read_to_end(&mut body)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::TimedOut
                || e.to_string().to_lowercase().contains("timeout")
            {
                FetchError::TooLong
            } else {
                FetchError::CutShort
            }
        })?;
    if body.len() as u64 > limits.max_bytes {
        return Err(FetchError::TooBig);
    }
    Ok(body)
}

#[cfg(all(test, feature = "http"))]
#[allow(clippy::unwrap_used, clippy::panic)]
mod fetch_tests {
    #[test]
    fn never_a_local_address_from_outside() {
        // WALLET-02: a pass, feed or link that names a home address is refused before anything goes
        use super::{fetch_outside, FetchError, FetchLimits};
        for url in [
            "https://192.168.1.20/pass",
            "https://localhost/feed",
            "https://nas.local/cal.ics",
            "https://[fd00::1]/x",
            "https://10.0.0.1:8443/",
        ] {
            assert_eq!(
                fetch_outside(url, FetchLimits::WEATHER, &[]),
                Err(FetchError::Local),
                "{url}"
            );
        }
        assert_eq!(
            fetch_outside("http://example.org/", FetchLimits::WEATHER, &[]),
            Err(FetchError::NotHttps)
        );
    }

    #[test]
    fn a_name_that_leads_home_is_refused_as_it_is_looked_up() {
        use ureq::unversioned::resolver::Resolver;
        let config = ureq::config::Config::default();
        let uri: ureq::http::Uri = "https://localhost:443/".parse().unwrap();
        let wait = ureq::unversioned::transport::NextTimeout::default();
        let outside = super::OutsideOnly {
            on: true,
            proxy_host: None,
            inner: Default::default(),
        };
        assert!(outside.resolve(&uri, &config, wait).is_err());
        // the proxy's own address (Orbot on this phone) is looked up as always
        let proxy = super::OutsideOnly {
            on: true,
            proxy_host: Some("localhost".into()),
            inner: Default::default(),
        };
        assert!(proxy.resolve(&uri, &config, wait).is_ok());
        let off = super::OutsideOnly {
            on: false,
            proxy_host: None,
            inner: Default::default(),
        };
        assert!(off.resolve(&uri, &config, wait).is_ok());
    }

    #[test]
    fn nobodys_addresses_are_refused_as_they_are_looked_up() {
        // Plenty Core 0.35.3: 0.0.0.0 reaches the phone itself, and isn't on any home network's list
        use ureq::unversioned::resolver::Resolver;
        let config = ureq::config::Config::default();
        let wait = ureq::unversioned::transport::NextTimeout::default();
        let outside = super::OutsideOnly {
            on: true,
            proxy_host: None,
            inner: Default::default(),
        };
        for url in [
            "https://0.0.0.0:443/",
            "https://[::]:443/",
            "https://224.0.0.1:443/",
        ] {
            let uri: ureq::http::Uri = url.parse().unwrap();
            assert!(outside.resolve(&uri, &config, wait).is_err(), "{url}");
        }
        assert_eq!(
            super::fetch_outside_hop("https://localhost/", super::FetchLimits::WEATHER, &[], true),
            Err(super::FetchError::Local)
        );
    }

    #[test]
    fn only_https() {
        assert!(super::fetch("http://example.com/", 10).is_err());
        assert!(super::fetch("ftp://example.com/", 10).is_err());
    }

    /// Needs the internet: `cargo test -p plenty-sync -- --ignored online`.
    #[test]
    #[ignore]
    fn online_fetch() {
        let got = super::fetch_limited(
            "https://api.open-meteo.com/v1/forecast?latitude=-35.28&longitude=149.13&current=temperature_2m",
            super::FetchLimits::WEATHER,
            &[("User-Agent", "PlentyCore-test")],
        )
        .unwrap();
        assert!(String::from_utf8_lossy(&got).contains("temperature_2m"));
        let small = super::FetchLimits {
            max_bytes: 10,
            ..super::FetchLimits::WEATHER
        };
        assert_eq!(
            super::fetch_limited("https://example.com/", small, &[]),
            Err(super::FetchError::TooBig)
        );
    }

    #[test]
    fn hop_plain_http_only_to_the_typed_home_address() {
        use super::{fetch_hop, FetchError, FetchLimits, Hop};
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for answer in [
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello",
                "HTTP/1.1 302 Found\r\nLocation: http://169.254.1.1/x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            ] {
                if let Ok((mut c, _)) = l.accept() {
                    let mut b = [0u8; 1024];
                    let _ = c.read(&mut b);
                    let _ = c.write_all(answer.as_bytes());
                }
            }
        });
        let url = format!("http://127.0.0.1:{port}/page");
        let limits = FetchLimits {
            connect: std::time::Duration::from_secs(3),
            total: std::time::Duration::from_secs(5),
            max_bytes: 1000,
        };
        assert_eq!(
            fetch_hop(&url, limits, &[], None),
            Err(FetchError::NotHttps)
        );
        assert_eq!(
            fetch_hop(&url, limits, &[], Some("192.168.1.9")),
            Err(FetchError::NotHttps)
        );
        assert_eq!(
            fetch_hop(&url, limits, &[], Some("127.0.0.1")),
            Ok(Hop::Page {
                body: b"hello".to_vec(),
                content_type: "text/html; charset=utf-8".into()
            })
        );
        // a redirect comes back as it was given, for the app to check: never followed
        assert_eq!(
            fetch_hop(&url, limits, &[], Some("127.0.0.1")),
            Ok(Hop::Redirect("http://169.254.1.1/x".into()))
        );
        assert_eq!(
            fetch_hop("ftp://127.0.0.1/", limits, &[], Some("127.0.0.1")),
            Err(FetchError::NotHttps)
        );
    }

    #[test]
    fn limited_only_https() {
        use super::{fetch_limited, FetchError, FetchLimits};
        for url in [
            "http://example.com/",
            "ftp://example.com/",
            "example.com",
            "",
        ] {
            assert_eq!(
                fetch_limited(url, FetchLimits::WEATHER, &[]),
                Err(FetchError::NotHttps)
            );
        }
    }

    #[test]
    fn limited_keeps_to_its_limits() {
        use super::{fetch_limited, FetchError, FetchLimits};
        use std::io::Read;
        use std::time::{Duration, Instant};
        // a server that accepts and then says nothing: the whole fetch gives up at its limit
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut c, _)) = l.accept() {
                let mut b = [0u8; 512];
                let _ = c.read(&mut b);
                std::thread::sleep(Duration::from_secs(3));
            }
        });
        let limits = FetchLimits {
            connect: Duration::from_secs(1),
            total: Duration::from_millis(700),
            max_bytes: 10,
        };
        let t = Instant::now();
        let got = fetch_limited(&format!("https://127.0.0.1:{port}/"), limits, &[]);
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
        assert!(
            matches!(got, Err(FetchError::TooLong | FetchError::Unreachable)),
            "{got:?}"
        );
        // nothing listening: unreachable, quickly
        let closed = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert_eq!(
            fetch_limited(&format!("https://127.0.0.1:{closed}/"), limits, &[]),
            Err(FetchError::Unreachable)
        );
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod resolve_tests {
    use super::resolve;

    #[test]
    fn redirects_are_made_whole_and_kept_to_https() {
        let base = "https://maps.apple/p/abc?x=1";
        assert_eq!(
            resolve(base, "next?y=2").as_deref(),
            Some("https://maps.apple/p/next?y=2")
        );
        assert_eq!(
            resolve("https://a.b", "c").as_deref(),
            Some("https://a.b/c")
        );
        assert_eq!(
            resolve(base, "HTTPS://Maps.Apple.com/?ll=1,2").as_deref(),
            Some("HTTPS://Maps.Apple.com/?ll=1,2")
        );
        assert_eq!(resolve(base, "ftp://x/"), None);
        assert_eq!(resolve("http://insecure/", "/x"), None);
    }

    /// Needs the internet: `cargo test -p plenty-sync -- --ignored online_step`.
    #[test]
    #[ignore]
    fn online_step() {
        let s = super::fetch_step("https://goo.gl/maps/x", super::FetchLimits::WEATHER, &[]);
        assert!(s.is_ok() || s.is_err());
    }
}
