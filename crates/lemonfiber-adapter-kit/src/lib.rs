//! What a plugin's adapter runs to speak lemonfiber's capability contracts.
//!
//! An adapter implements the ports of each capability it fills and hands them to a
//! [`Kit`]. The kit answers every request the core makes: each operation at its
//! contract's path, `about` and `ready`, and every one of them only under the plugin's
//! key, which the core wrote to the adapter's configuration directory before it started,
//! save the guard's question about an item, which carries the member's token alone, and
//! the operations a curator answers the request gate, which its own keys open too. An
//! adapter telling the core what happened is also pushed to by its upstream, at a path
//! carrying the secret it made for that alone, and any other route an adapter hands
//! the kit is answered beside these under whatever that route asks. [`run`] is the
//! adapter's whole process around the kit.

pub mod credential;
pub mod endpoint;
pub mod exporting;
mod gate;
pub mod guarding;
mod log;
pub mod members;
pub mod picture;
mod presented;
pub mod recounting;
pub mod running;
pub mod settings;
pub mod shared;
pub mod signing;
mod spawning;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod underway;
pub mod web;

pub use presented::presented;
pub use running::run;
pub use spawning::spawned;

use std::collections::BTreeMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Path as Segments, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use lemonfiber_contract::adapter::{KEY_FILE, Statement, UPSTREAM_FILE, about_path, ready_path};
use lemonfiber_contract::wire::{ACT, Answer, JSON, OPERATORS, PROBLEM};
use lemonfiber_contract::{Refusal, Served, carrying};
use tokio::net::TcpListener;

/// Whether the upstream answers, as an adapter finds out.
pub type Readiness = Arc<dyn Fn() -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync>;

/// An adapter's contracts, served under its plugin's key.
#[derive(Clone)]
pub struct Kit {
    key: String,
    statement: Statement,
    ready: Readiness,
    served: Vec<Served>,
    members: Option<members::Members>,
    gate: Option<PathBuf>,
    recounter: Option<recounting::Recounter>,
    routes: Router,
    underway: underway::Underway,
}

impl Kit {
    /// An adapter that answers under `key`, says it is what `statement` states, refuses each
    /// operation it withholds, serves nothing yet and says its upstream answers.
    #[must_use]
    pub fn new(key: impl Into<String>, statement: Statement) -> Self {
        Self {
            key: key.into(),
            statement,
            ready: Arc::new(|| Box::pin(async { true })),
            served: Vec::new(),
            members: None,
            gate: None,
            recounter: None,
            routes: Router::new(),
            underway: underway::Underway::default(),
        }
    }

    /// The same adapter, answering the guard's question about an item at
    /// [`members::MAY`] by `asking` its upstream with the member's token, presented as
    /// `presented` says.
    #[must_use]
    pub fn asked_by_members(
        mut self,
        presented: lemonfiber_ports::service::Presentation,
        asking: members::Asking,
    ) -> Self {
        self.members = Some(members::Members { presented, asking });
        self
    }

    /// The same adapter, also answering the request gate under each key the core wrote
    /// for it beside `configuration`, read again on every request, on the operations a
    /// curator answers the gate alone.
    #[must_use]
    pub fn asked_by_the_gate(mut self, configuration: impl Into<PathBuf>) -> Self {
        self.gate = Some(configuration.into());
        self
    }

    /// The same adapter, woken by its upstream's pushes at the secret path `recounter`
    /// keeps, and taking up what it kept when it starts serving.
    #[must_use]
    pub fn recounted_by(mut self, recounter: recounting::Recounter) -> Self {
        self.recounter = Some(recounter);
        self
    }

    /// The same adapter, saying whether its upstream answers by asking `ready`.
    #[must_use]
    pub fn ready_when(mut self, ready: Readiness) -> Self {
        self.ready = ready;
        self
    }

    /// The same adapter, also answering what `routes` answer, under whatever each of them
    /// asks of a request and never under the plugin's key.
    #[must_use]
    pub fn answering(mut self, routes: Router) -> Self {
        self.routes = self.routes.merge(routes);
        self
    }

    /// The same adapter, serving one more capability.
    #[must_use]
    pub fn serving(mut self, served: Served) -> Self {
        self.served.push(served);
        self
    }

    /// Every route the core asks, and every route it was handed to answer beside them.
    pub fn router(mut self) -> Router {
        let routes = std::mem::take(&mut self.routes);
        Router::new()
            .route(&about_path(), get(about))
            .route(&ready_path(), get(ready))
            .route(members::path(), get(members::may))
            .route(
                "/lemonfiber/{capability}/{major}/{operation}",
                post(operation),
            )
            .route(&format!("{}/{{secret}}", recounting::PUSHED), post(pushed))
            .with_state(Arc::new(self))
            .merge(routes)
    }
}

/// The plugin's key, as the core wrote it to the adapter's configuration directory.
///
/// # Errors
///
/// The error reading it, where the core wrote none.
pub fn key_in(configuration: &Path) -> std::io::Result<String> {
    std::fs::read_to_string(configuration.join(KEY_FILE)).map(|key| key.trim().to_owned())
}

/// The upstream's credential, as the core last wrote it to the adapter's configuration
/// directory: each of its parts by name.
///
/// Read again on each call, because the core rewrites it when it rotates or moves that
/// credential and the adapter never does. Each part but the account's name is left out of a
/// refusal of the operation under way.
///
/// # Errors
///
/// The error reading it, where the core wrote none, or [`std::io::ErrorKind::InvalidData`]
/// where what is there is larger than [`UPSTREAM_MOST`] or is not a JSON object of
/// strings. Neither error carries anything read from the file.
pub fn upstream_in(configuration: &Path) -> std::io::Result<BTreeMap<String, String>> {
    use std::io::Read as _;
    let file = std::fs::File::open(configuration.join(UPSTREAM_FILE))?;
    let mut written = Vec::new();
    file.take(UPSTREAM_MOST + 1).read_to_end(&mut written)?;
    if written.len() as u64 > UPSTREAM_MOST {
        return Err(unreadable(UNREAD_TOO_LARGE));
    }
    let parts: BTreeMap<String, String> =
        serde_json::from_slice(&written).map_err(|_| unreadable(UNREAD_NOT_STRINGS))?;
    presented::credential(&parts);
    Ok(parts)
}

/// The most an upstream's credential may hold, in bytes.
pub const UPSTREAM_MOST: u64 = 64 * 1024;

/// Said where the upstream's credential is larger than [`UPSTREAM_MOST`].
const UNREAD_TOO_LARGE: &str = "the upstream's credential is larger than an adapter reads";

/// Said where the upstream's credential is not a JSON object of strings.
const UNREAD_NOT_STRINGS: &str = "the upstream's credential is not a JSON object of strings";

/// An upstream's credential refused for `why`, carrying nothing read from it.
fn unreadable(why: &'static str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, why)
}

/// Answer the core at `address` until the process ends.
///
/// # Errors
///
/// The error binding `address` or serving on it.
pub async fn serve(kit: Kit, address: &str) -> std::io::Result<()> {
    serving(kit, bound(address).await?, std::future::pending()).await
}

/// A listener on `address`, the one place an adapter takes a socket.
async fn bound(address: &str) -> std::io::Result<TcpListener> {
    TcpListener::bind(address).await
}

/// Answer the core on `listener` until `stopped` completes.
///
/// # Errors
///
/// The error serving on it.
pub async fn serving(
    kit: Kit,
    listener: TcpListener,
    stopped: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    futures_util::future::OptionFuture::from(
        kit.recounter.as_ref().map(recounting::Recounter::resumed),
    )
    .await;
    axum::serve(listener, kit.router())
        .with_graceful_shutdown(stopped)
        .await
}

/// What the adapter says it is.
async fn about(State(kit): State<Arc<Kit>>, headers: HeaderMap) -> Response {
    match gate::caller(&kit, &headers) {
        gate::Caller::Core => json(&kit.statement.about()),
        gate::Caller::Gate => refused(&gate::disallowed("about")),
        gate::Caller::Nobody => unkeyed(),
    }
}

/// Whether its upstream answers.
async fn ready(State(kit): State<Arc<Kit>>, headers: HeaderMap) -> Response {
    match gate::caller(&kit, &headers) {
        gate::Caller::Core => json(&(kit.ready)().await),
        gate::Caller::Gate => refused(&gate::disallowed("ready")),
        gate::Caller::Nobody => unkeyed(),
    }
}

/// A push from the upstream, taken only at the secret path, waking the recounter to read
/// its history; anywhere else, nothing is there.
async fn pushed(State(kit): State<Arc<Kit>>, Segments(secret): Segments<String>) -> Response {
    let woken = kit
        .recounter
        .as_ref()
        .is_some_and(|recounter| recounter.woken_by(&secret));
    let status = if woken {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::NOT_FOUND
    };
    answered(status, None, Vec::new())
}

/// One operation of one capability, served from what fills it.
async fn operation(
    State(kit): State<Arc<Kit>>,
    Segments((capability, major, operation)): Segments<(String, String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let carries_a_secret = carrying::carries_a_secret(&capability, &operation);
    let in_own_words = |refusal: Refusal| {
        if carries_a_secret {
            refusal.in_its_own_words()
        } else {
            refusal
        }
    };
    let caller = gate::caller(&kit, &headers);
    match caller {
        gate::Caller::Core => {}
        gate::Caller::Gate if gate::admits(&capability, &major, &operation) => {}
        gate::Caller::Gate => return refused(&in_own_words(gate::disallowed(&operation))),
        gate::Caller::Nobody => return unkeyed(),
    }
    let Some(served) = kit
        .served
        .iter()
        .find(|served| served.capability == capability && format!("v{}", served.major) == major)
    else {
        return refused(&in_own_words(Refusal::unknown_operation(&operation)));
    };
    if let Some(withheld) = kit
        .statement
        .refusal(served.capability, served.major, &operation)
    {
        return refused(&in_own_words(withheld));
    }
    let asked = underway::Asked {
        capability: served.capability,
        operation: &operation,
        body: &body,
    };
    let is_the_operators = caller == gate::Caller::Core && carries_an_act(&headers);
    let (serving, asking, sent) = (served.clone(), operation.clone(), body.to_vec());
    let asked_with = body.clone();
    let capability = served.capability;
    let answering = async move {
        let answer = async {
            let answer = serving.dispatch(&asking, sent);
            let answer = if carries_a_secret {
                guarding::guarded(&asking, &asked_with, answer).await
            } else {
                presented::unrepeated(&asking, answer).await
            };
            answer.map_err(|refusal| guarding::noted(capability, &asking, refusal))
        };
        if is_the_operators {
            signing::for_the_operator(answer).await
        } else {
            answer.await
        }
    };
    match kit.underway.carried_out(asked, answering).await {
        Ok(Answer::Json(answer)) => answered(StatusCode::OK, Some(JSON), answer),
        Ok(Answer::Reset) => answered(StatusCode::RESET_CONTENT, None, Vec::new()),
        Err(refusal) => refused(&in_own_words(refusal)),
    }
}

/// Whether `headers` say that the request is for an act of the operator's.
fn carries_an_act(headers: &HeaderMap) -> bool {
    headers
        .get(ACT)
        .is_some_and(|value| value.as_bytes() == OPERATORS.as_bytes())
}

/// The key a request carries as its bearer, or nothing.
fn offered(headers: &HeaderMap) -> &str {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or_default()
}

/// Whether `offered` is the secret `mine`, compared in a time that depends on neither
/// where the two differ nor whether their lengths match, and never where `mine` is empty.
#[must_use]
pub fn same_secret(mine: &str, offered: &str) -> bool {
    !mine.is_empty() && lemonfiber_ports::digest::same(mine, offered)
}

/// A request without the plugin's key.
fn unkeyed() -> Response {
    answered(StatusCode::UNAUTHORIZED, None, Vec::new())
}

/// A refusal, as the problem document the contract declares.
fn refused(refusal: &Refusal) -> Response {
    let status = StatusCode::from_u16(refusal.kind.status()).unwrap_or(StatusCode::BAD_GATEWAY);
    answered(
        status,
        Some(PROBLEM),
        serde_json::to_vec(refusal).unwrap_or_default(),
    )
}

/// A JSON answer.
fn json(answer: &impl serde::Serialize) -> Response {
    answered(
        StatusCode::OK,
        Some(JSON),
        serde_json::to_vec(answer).unwrap_or_default(),
    )
}

/// A response with `status`, typed as `sort`, carrying `body`.
fn answered(status: StatusCode, sort: Option<&'static str>, body: Vec<u8>) -> Response {
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    if let Some(sort) = sort {
        response
            .headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static(sort));
    }
    response
}

#[cfg(test)]
mod tests;
