//! Speaking HTTP to services, for real.
//!
//! The whole of this adapter is translation: turn a [`Request`] into a `reqwest`
//! call, turn what comes back into a [`Response`], and turn a transport failure
//! into [`Unreachable`]. No decisions — those belong above the port, where a fake
//! stands in for this. `reqwest` is confined here and nowhere else.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::HeaderValue;
use reqwest::Url;

use lemonfiber_error::withheld::without_credentials;
use lemonfiber_error::withheld::REDACTED;
use lemonfiber_ports::http::{Fetched, Http, Method, Request, Response, Sessions, Unreachable};

/// How long to wait for a service to accept a connection before treating it as
/// not answering. One that is up answers a local connection at once; the wait is
/// only ever spent on one that is not there.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How long to wait for a whole request to complete. Generous enough for a
/// service still warming up on first contact, bounded so a socket that accepts a
/// connection but never sends a reply cannot hang a seed run without end.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Where a request is allowed to end up: at the address it was sent to, and
/// nowhere else.
///
/// reqwest's default follows up to ten hops, and on a cross-host one it strips
/// `Authorization`, `Cookie` and `Proxy-Authorization`. None of those is the
/// credential this product sends. A \*arr authenticates by `X-Api-Key` and an
/// indexer by a parameter in the query, so a service answering `302 Location: …`
/// hands both to a host of its choosing — as does the `Referer` reqwest adds,
/// which quotes the original URL and the query with it.
///
/// Every service here is somebody else's container image on loopback or on the
/// stack's own network, and none of them has a reason to redirect; the addresses on
/// the internet that are asked for anything answer directly. So a hop is refused
/// rather than filtered, which also makes it visible: the status comes back as the
/// answer it is, into `outbound.log` and to the caller, instead of being taken
/// quietly under an address the record still shows as loopback.
fn no_redirect() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::none()
}

/// The most of an answer's body that is read, in bytes.
///
/// Enough for the largest answer any service here gives — a whole library listed by an
/// \*arr runs to tens of megabytes on a large one — and a bound on what a service that
/// answers without end, or announces more than that, can make this process hold.
const BODY_LIMIT: usize = 128 * 1024 * 1024;

/// An HTTP client backed by `reqwest`, with rustls so the static Linux build
/// needs no system TLS library.
#[derive(Debug, Clone)]
pub struct Web {
    client: reqwest::Client,
    /// The cookies every client this builds keeps, so a request held to checked
    /// addresses carries the session one sent the ordinary way set, and the other way
    /// round.
    cookies: Arc<PerOrigin>,
    /// The most of an answer's body read before it is refused.
    limit: usize,
}

impl Web {
    /// A client ready to send requests.
    ///
    /// The builder fails only where the TLS backend cannot initialise — a
    /// process-wide impossibility with rustls, not a per-request condition — so
    /// construction stays infallible for callers rather than threading a `Result`
    /// through every use.
    ///
    /// A cookie store is kept because one service needs it: qBittorrent's web UI
    /// authenticates a session by a cookie set at login and expected on the calls
    /// that follow. It is [`PerOrigin`] rather than the default one, which would
    /// hand that session to every other service on the machine — see there for why.
    ///
    /// A redirect is never followed, and that is a security decision rather than a
    /// simplification: a request here carries the service's credential in
    /// `X-Api-Key`, or an indexer's in the query, and a hop would carry both to
    /// whatever host the answer named. See `no_redirect`.
    #[must_use]
    pub fn new() -> Self {
        // Building only fails if the TLS backend cannot initialise, which the bundled
        // rustls provider does not do at runtime — so this is infallible in practice.
        // The `unwrap_or_default` names that rather than `expect` (which the lints
        // forbid); were it ever to fire, the default client finds no crypto provider
        // installed and panics — acceptable only because it is unreachable.
        let cookies = Arc::new(PerOrigin::default());
        Self {
            client: builder(&cookies, CONNECT_TIMEOUT)
                .and_then(|built| built.build().ok())
                .unwrap_or_default(),
            cookies,
            limit: BODY_LIMIT,
        }
    }

    /// The same client, reading no more than `bytes` of any answer's body.
    #[must_use]
    pub const fn limited(mut self, bytes: usize) -> Self {
        self.limit = bytes;
        self
    }
}

/// A new client for each session, keeping no cookie another one set.
#[derive(Debug, Clone, Copy, Default)]
pub struct Fresh;

impl Sessions for Fresh {
    fn opened(&self) -> Arc<dyn Http> {
        Arc::new(Web::new())
    }
}

impl Default for Web {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Http for Web {
    async fn send(&self, request: &Request) -> Result<Response, Unreachable> {
        read_as_text(self, request, None).await
    }

    async fn send_octets(&self, request: &Request, octets: &[u8]) -> Result<Response, Unreachable> {
        read_as_text(self, request, Some(octets)).await
    }

    async fn fetch(&self, request: &Request, most: usize) -> Result<Fetched, Unreachable> {
        let client = self.client_for(request)?;
        sent(&client, request, None, most.min(self.limit)).await
    }

    async fn fetch_apart(
        &self,
        request: &Request,
        held: Option<&str>,
        most: usize,
    ) -> Result<Fetched, Unreachable> {
        let client = apart(request, held)?;
        sent(&client, request, None, most.min(self.limit)).await
    }
}

/// A client no other request shares, which holds no cookie, and accepts the one certificate
/// `held` is the SHA-256 of, where it is given.
fn apart(request: &Request, held: Option<&str>) -> Result<reqwest::Client, Unreachable> {
    match held {
        Some(pin) => lemonfiber_pinned::client(&[pin.to_owned()], Some(REQUEST_TIMEOUT)),
        None => builder(
            &Arc::new(PerOrigin::default()),
            request.connect_within(CONNECT_TIMEOUT),
        )
        .and_then(|built| built.build().ok()),
    }
    .ok_or_else(|| {
        Unreachable::once(
            &without_credentials(&request.url),
            "no connection of its own could be set up for it, so nothing was asked",
        )
    })
}

/// The answer as text, or the failure to reach it where it was larger than the limit.
async fn read_as_text(
    web: &Web,
    request: &Request,
    octets: Option<&[u8]>,
) -> Result<Response, Unreachable> {
    let client = web.client_for(request)?;
    let fetched = sent(&client, request, octets, web.limit).await?;
    let Some(bytes) = fetched.bytes else {
        return Err(oversized(request, web.limit));
    };
    Ok(Response {
        status: fetched.status,
        headers: fetched.headers,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    })
}

/// That an answer was larger than `limit`, as the failure to reach it.
fn oversized(request: &Request, limit: usize) -> Unreachable {
    Unreachable {
        url: without_credentials(&request.url),
        reason: format!("the answer was larger than {limit} bytes, so it was not read"),
        attempts: 1,
        connected: true,
        timed_out: false,
    }
}

impl Web {
    /// The client a request is sent with: the shared one, one held to the addresses the
    /// request was checked against, or one that connects within a deadline shorter than
    /// the shared one waits to connect. A clone of the shared one is a handle to it, and it
    /// is the client where the shorter one could not be built, which happens only where the
    /// TLS the shared one was built with could not be set up.
    fn client_for(&self, request: &Request) -> Result<reqwest::Client, Unreachable> {
        let connect = request.connect_within(CONNECT_TIMEOUT);
        if let Some(addresses) = request.pinned.as_deref() {
            return pinned(&self.cookies, &request.url, addresses, connect);
        }
        if connect >= CONNECT_TIMEOUT {
            return Ok(self.client.clone());
        }
        Ok(builder(&self.cookies, connect)
            .and_then(|built| built.build().ok())
            .unwrap_or(self.client.clone()))
    }
}

/// Every client this adapter sends with, connecting within `connect`, before anything
/// one request asks of it, or nothing where its TLS could not be set up.
fn builder(cookies: &Arc<PerOrigin>, connect: Duration) -> Option<reqwest::ClientBuilder> {
    let tls = crate::tls::bundled()?;
    #[expect(
        clippy::disallowed_methods,
        reason = "the one builder this adapter makes, which every client takes its TLS from"
    )]
    let builder = reqwest::Client::builder();
    Some(
        builder
            .tls_backend_preconfigured(tls)
            .cookie_provider(Arc::clone(cookies))
            .redirect(no_redirect())
            .connect_timeout(connect)
            .timeout(REQUEST_TIMEOUT),
    )
}

/// A client that connects to these addresses for the host `url` names within `connect`,
/// and asks the resolver nothing about it.
///
/// A client of its own, because what a name resolves to is a setting of the client
/// rather than of a request. A pin to no address is refused rather than read as no pin,
/// which would hand the name back to the resolver it was checked against.
fn pinned(
    cookies: &Arc<PerOrigin>,
    url: &str,
    addresses: &[IpAddr],
    connect: Duration,
) -> Result<reqwest::Client, Unreachable> {
    let refused = || {
        Unreachable::once(
            &without_credentials(url),
            "it could not be held to the addresses it was checked against, so nothing was asked",
        )
    };
    let host = Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_owned))
        .filter(|_| !addresses.is_empty())
        .ok_or_else(refused)?;
    let held: Vec<SocketAddr> = addresses
        .iter()
        .map(|address| SocketAddr::new(*address, 0))
        .collect();
    builder(cookies, connect)
        .and_then(|built| built.resolve_to_addrs(&host, &held).build().ok())
        .ok_or_else(refused)
}

/// The request built, sent, and read back — or the one failure that says why not.
async fn sent(
    client: &reqwest::Client,
    request: &Request,
    octets: Option<&[u8]>,
    limit: usize,
) -> Result<Fetched, Unreachable> {
    let mut builder = match request.method {
        Method::Get => client.get(&request.url),
        Method::Post => client.post(&request.url),
        Method::Put => client.put(&request.url),
        Method::Patch => client.patch(&request.url),
        Method::Delete => client.delete(&request.url),
    };
    for (name, value) in &request.headers {
        builder = builder.header(name, value);
    }
    if let Some(body) = &request.body {
        builder = builder.body(body.clone());
    }
    if let Some(octets) = octets {
        builder = builder.body(octets.to_vec());
    }
    if let Some(deadline) = request.deadline {
        builder = builder.timeout(deadline);
    }

    // A transport error's own words can quote the URL it failed on, and a URL can
    // carry a credential in its query — an indexer authenticates by a query
    // parameter, not a header. Which parameter holds it is not a question this code
    // can answer, so it does not ask: the query goes wholesale, out of the URL kept
    // on the failure and out of the reason read from the error.
    let query = query_of(&request.url);
    //
    // The URL comes off the error before it is read, so the address with whatever it
    // carries in front of its host never reaches the reason; the query rule stays as
    // the second wall behind that.
    let unreachable = |error: reqwest::Error| Unreachable {
        url: without_credentials(&request.url),
        connected: !error.is_connect(),
        timed_out: error.is_timeout(),
        reason: withheld_query(&error.without_url().to_string(), query),
        attempts: 1,
    };

    // The status is read before the body, because a body that fails to arrive
    // still leaves the status known — but the port reports one Response or
    // none, so a truncated body is a failure to reach rather than a partial
    // answer.
    let mut response = builder.send().await.map_err(unreachable)?;
    let status = response.status().as_u16();
    // Read before the body, because reading the body consumes the response. A header
    // whose value is not text is dropped rather than lossily rendered: what a caller
    // does with one of these is compare it to something a manifest spelled out, and a
    // replacement character compared against a declared media type would be a
    // mismatch nobody could explain from either side.
    let headers = response
        .headers()
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_owned(), value.to_owned()))
        })
        .collect();
    // Not read where it announces more than the limit, and no further than the limit
    // where it announces nothing or less than it sends.
    let mut bytes = Vec::new();
    let mut whole = response
        .content_length()
        .is_none_or(|announced| announced <= limit as u64);
    while whole {
        let Some(chunk) = response.chunk().await.map_err(unreachable)? else {
            break;
        };
        whole = bytes.len() + chunk.len() <= limit;
        if whole {
            bytes.extend_from_slice(&chunk);
        }
    }
    Ok(Fetched {
        status,
        headers,
        bytes: whole.then_some(bytes),
    })
}

/// The whole of a URL's query, where it carries one.
///
/// The whole of it, and not the parameters within it that read as credentials, because
/// a parameter's name belongs to whoever wrote the service rather than to lemonfiber. A
/// name rule caught `apikey` by the accident of its holding `KEY`, and caught neither
/// the `r=` a Newznab-family indexer authenticates by nor a `sid=` session — guessing at
/// somebody else's vocabulary, and wrong wherever they chose a word nobody here listed.
///
/// So the answer is the one [`without_credentials`] already gives on the same value on the
/// settings surface: a query nobody reads is a smaller loss than a key everybody can.
fn query_of(url: &str) -> Option<&str> {
    url.split_once('?')
        .map(|(_, query)| query)
        .filter(|query| !query.is_empty())
}

/// `text` with `query` blotted out wherever it appears — what makes a transport error's
/// own sentence safe to show, since that sentence quotes the URL it failed on.
fn withheld_query(text: &str, query: Option<&str>) -> String {
    query.map_or_else(|| text.to_owned(), |query| text.replace(query, REDACTED))
}

/// Cookies kept apart by the exact origin that set them.
///
/// reqwest's own store follows the cookie specification, which scopes a cookie to a
/// **host** and deliberately does not isolate by port. Every service in this stack is
/// a different port on `127.0.0.1`, so that specification-correct behaviour hands
/// qBittorrent's session cookie to every other service on the machine: nineteen
/// third-party images receiving a live credential for the download client, on every
/// dashboard refresh and every queue read. Those images are not attackers, but they
/// are somebody else's code, and a credential that reaches them is a credential
/// outside this product's control.
///
/// So this keeps cookies by scheme, host **and** port, and returns one only to the
/// origin that set it. Deliberately narrower than the specification: nothing here
/// talks to a site that expects its cookies shared across its own ports, and the
/// cost of being wrong in that direction is a login that has to happen again.
///
/// The attributes after the first `;` of a `Set-Cookie` are not read. They govern
/// sharing and lifetime, and this store is already stricter than any of them would
/// ask for — it shares with nothing and lives no longer than the process.
#[derive(Default)]
pub struct PerOrigin {
    /// The cookies each origin set, by name, so a later value replaces an earlier one.
    held: Mutex<BTreeMap<String, BTreeMap<String, String>>>,
}

impl std::fmt::Debug for PerOrigin {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("PerOrigin").finish_non_exhaustive()
    }
}

impl reqwest::cookie::CookieStore for PerOrigin {
    fn set_cookies(&self, headers: &mut dyn Iterator<Item = &HeaderValue>, url: &Url) {
        let pairs: Vec<(String, String)> = headers.filter_map(pair).collect();
        if let Ok(mut held) = self.held.lock() {
            held.entry(origin(url)).or_default().extend(pairs);
        }
    }

    fn cookies(&self, url: &Url) -> Option<HeaderValue> {
        let held = self.held.lock().ok()?;
        let jar = held.get(&origin(url))?;
        let said = jar.iter().fold(String::new(), |mut all, (name, value)| {
            if !all.is_empty() {
                all.push_str("; ");
            }
            all.push_str(name);
            all.push('=');
            all.push_str(value);
            all
        });
        HeaderValue::from_str(&said).ok()
    }
}

/// The name and value a `Set-Cookie` carries, where it carries a readable one.
fn pair(header: &HeaderValue) -> Option<(String, String)> {
    let said = header.to_str().ok()?;
    let (name, value) = said.split(';').next()?.split_once('=')?;
    Some((name.trim().to_owned(), value.trim().to_owned()))
}

/// Scheme, host and port together — what "the same service" means on a machine
/// running twenty of them behind one address.
fn origin(url: &Url) -> String {
    format!(
        "{}://{}:{}",
        url.scheme(),
        url.host_str().unwrap_or_default(),
        url.port_or_known_default().unwrap_or_default()
    )
}

#[cfg(test)]
mod tests;
