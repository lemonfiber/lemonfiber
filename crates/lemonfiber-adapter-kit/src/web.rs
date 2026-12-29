//! Speaking HTTP to an upstream, for real: a [`Request`] turned into a `reqwest` call and
//! what comes back turned into a [`Response`], bounded in time and in size.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_error::withheld::REDACTED;
use lemonfiber_ports::http::{Fetched, Http, Method, Request, Response, Unreachable};
use reqwest::cookie::Jar;
use rustls::{ClientConfig, RootCertStore};

/// How long reaching the upstream may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// How long one call may take, its answer read whole.
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// The most of an answer read.
pub const BODY_LIMIT: usize = 16 * 1024 * 1024;

/// An HTTP client that follows no redirect and reads no more than [`BODY_LIMIT`].
#[derive(Debug, Clone)]
pub struct Web {
    /// The client every call is sent through, unless its deadline is shorter than the
    /// client waits to connect.
    client: reqwest::Client,
    /// The cookies carried from one call to the next, where sessions are kept.
    sessions: Option<Arc<Jar>>,
    /// How long a call's answer may take, where the call states no deadline.
    within: Duration,
}

impl Web {
    /// A client ready to send requests, carrying no cookie from one to the next.
    ///
    /// # Errors
    ///
    /// The error building the client.
    pub fn new() -> Result<Self, reqwest::Error> {
        Self::built(false, REQUEST_TIMEOUT)
    }

    /// A client carrying no cookie from one call to the next that waits up to `within`
    /// for a call's answer, for an upstream whose operation takes longer than a call
    /// usually may.
    ///
    /// # Errors
    ///
    /// The error building the client.
    pub fn waiting(within: Duration) -> Result<Self, reqwest::Error> {
        Self::built(false, within)
    }

    /// A client that carries the session cookie an upstream sets on a sign-in to the
    /// calls after it.
    ///
    /// # Errors
    ///
    /// The error building the client.
    pub fn keeping_sessions() -> Result<Self, reqwest::Error> {
        Self::built(true, REQUEST_TIMEOUT)
    }

    /// A client, carrying cookies from one call to the next where `sessions` says so,
    /// that waits up to `within` for a call's answer.
    fn built(sessions: bool, within: Duration) -> Result<Self, reqwest::Error> {
        let sessions = sessions.then(Arc::default);
        client(sessions.as_ref(), within, CONNECT_TIMEOUT).map(|client| Self {
            client,
            sessions,
            within,
        })
    }

    /// The client `request` is sent through: the shared one, or one that connects within
    /// a deadline shorter than the shared one waits to connect. Building that one fails
    /// only where the TLS the shared one was built with could not be set up, so the shared
    /// one is the client where it does.
    fn client_for(&self, request: &Request) -> reqwest::Client {
        let connect = request.connect_within(CONNECT_TIMEOUT);
        if connect >= CONNECT_TIMEOUT {
            return self.client.clone();
        }
        client(self.sessions.as_ref(), self.within, connect).unwrap_or(self.client.clone())
    }
}

/// A client following no redirect, carrying `sessions` where there are any, that connects
/// within `connect` and waits up to `within` for a call's answer.
fn client(
    sessions: Option<&Arc<Jar>>,
    within: Duration,
    connect: Duration,
) -> Result<reqwest::Client, reqwest::Error> {
    let builder = client_builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(connect)
        .timeout(within);
    match sessions {
        Some(jar) => builder.cookie_provider(Arc::clone(jar)),
        None => builder,
    }
    .build()
}

/// A `reqwest` client builder over the TLS an adapter speaks, for a call [`Web`] does not
/// make. reqwest builds no client over TLS it was not handed, so every client an adapter
/// builds starts here.
pub fn client_builder() -> reqwest::ClientBuilder {
    with_tls(bundled_tls().ok())
}

/// TLS over aws-lc-rs, trusting the roots bundled into the build, so an adapter reads no
/// certificate store of the machine it runs on.
fn bundled_tls() -> Result<ClientConfig, rustls::Error> {
    let roots: RootCertStore = webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect();
    Ok(
        ClientConfig::builder_with_provider(
            Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
        )
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth(),
    )
}

/// A builder holding `tls`, or, where there is none, one reqwest refuses to build.
fn with_tls(tls: Option<ClientConfig>) -> reqwest::ClientBuilder {
    #[expect(
        clippy::disallowed_methods,
        reason = "the one builder this crate makes, which every client takes its TLS from"
    )]
    let builder = reqwest::Client::builder();
    match tls {
        Some(tls) => builder.tls_backend_preconfigured(tls),
        None => builder.tls_backend_preconfigured(()),
    }
}

#[async_trait]
impl Http for Web {
    async fn send(&self, request: &Request) -> Result<Response, Unreachable> {
        read_as_text(&self.client_for(request), request, None, BODY_LIMIT).await
    }

    async fn send_octets(&self, request: &Request, octets: &[u8]) -> Result<Response, Unreachable> {
        read_as_text(&self.client_for(request), request, Some(octets), BODY_LIMIT).await
    }

    async fn fetch(&self, request: &Request, most: usize) -> Result<Fetched, Unreachable> {
        sent(
            &self.client_for(request),
            request,
            None,
            most.min(BODY_LIMIT),
        )
        .await
    }
}

/// What `request`, carrying `octets` in place of its own body where there are any, was
/// answered, read as text, refused where it is larger than `most`.
async fn read_as_text(
    client: &reqwest::Client,
    request: &Request,
    octets: Option<&[u8]>,
    most: usize,
) -> Result<Response, Unreachable> {
    let fetched = sent(client, request, octets, most).await?;
    let Some(bytes) = fetched.bytes else {
        return Err(Unreachable::once(
            &request.url,
            "the answer was larger than this adapter reads",
        ));
    };
    Ok(Response {
        status: fetched.status,
        headers: fetched.headers,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    })
}

/// What `request`, carrying `octets` in place of its own body where there are any, was
/// answered: its status, headers and up to `most` bytes of its body.
async fn sent(
    client: &reqwest::Client,
    request: &Request,
    octets: Option<&[u8]>,
    most: usize,
) -> Result<Fetched, Unreachable> {
    let unreached = |why: reqwest::Error| unanswered(request, !why.is_connect(), why);
    let mut built = client.request(method(request.method), &request.url);
    for (name, value) in &request.headers {
        built = built.header(name, value);
    }
    let text = request.body.as_deref().map(str::as_bytes);
    if let Some(body) = octets.or(text) {
        built = built.body(body.to_vec());
    }
    if let Some(deadline) = request.deadline {
        built = built.timeout(deadline);
    }
    let mut answer = built.send().await.map_err(unreached)?;
    let status = answer.status().as_u16();
    let headers = answer
        .headers()
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_owned(), value.to_owned()))
        })
        .collect();
    let mut bytes = Vec::new();
    let mut within = true;
    while let Some(chunk) = answer.chunk().await.map_err(unreached)? {
        if bytes.len() + chunk.len() > most {
            within = false;
            break;
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Fetched {
        status,
        headers,
        bytes: within.then_some(bytes),
    })
}

/// `request` unanswered for `why`, connected or not, with its query withheld.
fn unanswered(request: &Request, connected: bool, why: reqwest::Error) -> Unreachable {
    let query = query_of(&request.url);
    Unreachable {
        url: withheld(&request.url, query),
        connected,
        timed_out: why.is_timeout(),
        reason: withheld(&why.without_url().to_string(), query),
        attempts: 1,
    }
}

/// The whole of a URL's query, where it carries one: an upstream may take its key there,
/// and which parameter holds it is the upstream's own word, so none of it is shown.
fn query_of(url: &str) -> Option<&str> {
    url.split_once('?')
        .map(|(_, query)| query)
        .filter(|query| !query.is_empty())
}

/// `text` with `query` withheld wherever it appears.
fn withheld(text: &str, query: Option<&str>) -> String {
    query.map_or_else(|| text.to_owned(), |query| text.replace(query, REDACTED))
}

/// The verb `reqwest` sends for `method`.
fn method(method: Method) -> reqwest::Method {
    match method {
        Method::Get => reqwest::Method::GET,
        Method::Post => reqwest::Method::POST,
        Method::Put => reqwest::Method::PUT,
        Method::Patch => reqwest::Method::PATCH,
        Method::Delete => reqwest::Method::DELETE,
    }
}

#[cfg(test)]
mod tests;
