//! What the stack's own containers are answered, on the listener that is theirs alone.
//!
//! Two doors and nothing else: where a service tells the core what happened, and where a
//! renderer reads the metrics. No session, no token of the web surface and no page is served
//! here, so nothing a browser or a household member holds opens anything.
//!
//! **A key is judged before anything else is read.** Each door takes only the keys minted for
//! it, compared in constant time, and whatever comes without one is answered the same bare
//! refusal at both: nothing says which door it was, what was wrong with what was sent, or that
//! anything was read at all. What was offered is written nowhere.

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::Router;
use lemonfiber_core::app::admitting::Arrived;
use lemonfiber_core::app::Ctx;
use tokio::sync::Semaphore;

use crate::notify_events::{BEARER, EVENTS};
use crate::routing::{Commanding, Rehearsable};
use crate::serve::{carrying, SENTENCE};

/// The most bytes of a request's body that are read.
const LARGEST: usize = 64 * 1024;

/// How many of each door's requests are carried out at once; one more waits its turn within
/// its own time.
const AT_ONCE: usize = 2;

/// The run every request here is carried out in.
#[derive(Clone)]
struct Running(Arc<Ctx>);

impl Rehearsable for Running {
    fn rehearsed(&self) -> Self {
        Self(crate::actions::asked_of(&self.0, true))
    }
}

impl Commanding for Running {
    fn ctx(&self) -> &Ctx {
        &self.0
    }
}

/// One of the two doors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Door {
    /// Where a service tells the core what happened.
    Telling,
    /// Where a renderer reads the metrics.
    Reading,
}

impl Door {
    /// The door `path` is, where it is one.
    fn at(path: &str) -> Option<Self> {
        if path == EVENTS {
            Some(Self::Telling)
        } else if crate::metrics_query::reads_the_store(path) {
            Some(Self::Reading)
        } else {
            None
        }
    }

    /// Whether `presented` is a key minted for it.
    fn opens(self, ctx: &Ctx, presented: &str) -> bool {
        match self {
            Self::Telling => lemonfiber_core::notify::events::holds(ctx, presented),
            Self::Reading => lemonfiber_core::metrics_query::holds(ctx, presented),
        }
    }
}

/// What every request is judged against.
#[derive(Clone)]
struct Judging {
    /// The run the keys are read through.
    ctx: Arc<Ctx>,
    /// How long one request may take, from its headers to its answer.
    within: Duration,
    /// The turns events are taken in.
    telling: Arc<Semaphore>,
    /// The turns queries are answered in.
    reading: Arc<Semaphore>,
}

/// Everything the listener answers for `ctx`'s stack, each request given `within`.
///
/// What it counts of keys presented is its own, so nothing offered at the web surface holds
/// back a service here.
pub fn routes(ctx: &Ctx, within: Duration) -> Router {
    let mut ctx = ctx.clone();
    ctx.admitting = Arc::default();
    let ctx = Arc::new(ctx);
    let doors: Router = crate::notify_events::routes()
        .merge(crate::metrics_query::routes())
        .with_state(Running(Arc::clone(&ctx)));
    doors
        .fallback(|| async { bare(StatusCode::NOT_FOUND) })
        .method_not_allowed_fallback(|| async { bare(StatusCode::METHOD_NOT_ALLOWED) })
        .layer(DefaultBodyLimit::max(LARGEST))
        .layer(middleware::from_fn_with_state(
            Judging {
                ctx,
                within,
                telling: Arc::new(Semaphore::new(AT_ONCE)),
                reading: Arc::new(Semaphore::new(AT_ONCE)),
            },
            judged,
        ))
}

/// Let a request through where it is at one of the doors with a key minted for it, over a
/// connection that may carry one, and carry it out in its door's turn within its time.
///
/// What is carried out holds its turn until it ends, even where its time is over first, so
/// the work under way never exceeds the turns.
async fn judged(State(judging): State<Judging>, request: Request, next: Next) -> Response {
    let Some(door) = Door::at(request.uri().path()) else {
        return bare(StatusCode::NOT_FOUND);
    };
    let encrypted = request
        .extensions()
        .get::<Arrived>()
        .is_some_and(|arrived| arrived.encrypted);
    let opened =
        encrypted && presented(request.headers()).is_some_and(|key| door.opens(&judging.ctx, key));
    if !opened {
        return bare(StatusCode::UNAUTHORIZED);
    }
    let turns = match door {
        Door::Telling => judging.telling,
        Door::Reading => judging.reading,
    };
    let answered = tokio::time::timeout(judging.within, async move {
        let turn = turns.acquire_owned().await.ok()?;
        tokio::spawn(async move {
            let answered = next.run(request).await;
            drop(turn);
            answered
        })
        .await
        .ok()
    })
    .await;
    match answered {
        Ok(Some(answered)) => answered,
        Ok(None) | Err(_) => bare(StatusCode::SERVICE_UNAVAILABLE),
    }
}

/// The key `headers` present.
fn presented(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix(BEARER))
        .filter(|key| !key.is_empty())
}

/// `status` and nothing more.
fn bare(status: StatusCode) -> Response {
    carrying(status, SENTENCE, Body::empty())
}
