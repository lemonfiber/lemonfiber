//! The stream a browser leaves open, and what it hears on it.
//!
//! Everything else here answers a question and closes. This one stays, which
//! makes two things a client cannot otherwise know its own concern. Whether the
//! server is still there, which silence alone does not say — so silence is
//! broken on a beat. And where a client got to before it was cut off, which is
//! what an id on every event and a backlog behind them answer.
//!
//! What the stream will not do is make a gap look like continuity. A figure
//! gathered before a client was disconnected is not handed back to it as though
//! it were current; only a gather made since is.

pub mod backlog;
pub mod copying;
pub mod dashboard;
pub mod extending;
pub mod live;
pub mod saying;
pub mod settings;
pub mod stepping;
pub mod theirs;
pub mod wire;

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Response, StatusCode};
use axum::Router;
use lemonfiber_core::model::kind::Kind;

use lemonfiber_core::app::{dispatch, Command, Ctx, Polled, Surfacing};

use crate::admission::Knocking;
use crate::guard::{Arrived, Binding, Token};
use crate::routing::{Rehearsable, Serves};
use crate::serve::{admitted, carrying, STREAM};

use self::live::{Gathering, Listening, Live};
use self::theirs::Theirs;
use self::wire::Audience;

/// Where the stream is served.
pub const PATH: &str = "/api/events";

/// How long a stream's last yes to whether it may go on stands before it is asked again.
///
/// The beat, so a quiet stream is asked as often as it was before and a busy one no
/// more often than a quiet one.
pub const RECHECKED_EVERY: Duration = wire::BEAT;

/// The header a client returning to the stream says where it got to in.
pub const LAST_EVENT_ID: &str = "Last-Event-ID";

/// What answering the stream takes: who may listen, and what they hear.
pub struct Streaming {
    /// This run's token, which every request must carry.
    ///
    /// The same one the rest of the surface is guarded by, shared rather than
    /// minted again: two secrets for one run would be a run a client could be
    /// admitted to half of.
    pub token: Arc<Token>,
    /// Where this server is listening, as much of it as every request must name.
    pub bound: Binding,
    /// The one gather, and everyone already listening to it.
    pub live: Arc<Live>,
    /// The context the rest of the surface dispatches through: who a listener is, and
    /// the world a household member's own stream reads in.
    pub reading: Arc<Ctx>,
}

impl Rehearsable for Arc<Streaming> {
    fn rehearsed(&self) -> Self {
        Arc::new(Streaming {
            token: Arc::clone(&self.token),
            bound: self.bound.clone(),
            live: Arc::clone(&self.live),
            reading: crate::actions::asked_of(&self.reading, true),
        })
    }
}

/// What `polled` answers through dispatch, said as `event`, where it answers at all: as a
/// key is answered with it where every listener may hear that event.
pub(crate) async fn read(
    ctx: &Ctx,
    polled: Polled,
    event: wire::EventKind,
) -> Option<wire::Rendered> {
    let ctx = ctx.clone().by_itself();
    let outcome = dispatch(Command::Surface(Surfacing::Polled(polled)), &ctx)
        .await
        .ok()?;
    let outcome = match event.audience() {
        Audience::Anyone => outcome.for_a_key(),
        _ => outcome,
    };
    wire::Rendered::of(event, &outcome)
}

/// The event stream's route, for the surface to merge with the rest.
///
/// It carries its own state rather than the one the other endpoints share,
/// because what it needs is what is being said and not the world a command runs
/// against. So it arrives already stated and merges at the top of the tree.
pub fn routes(streaming: Arc<Streaming>) -> Router {
    served().with_state(streaming)
}

/// The stream's route as [`routes`] serves it and the contract lists it, answering
/// under every kind of event it says.
#[must_use]
pub fn served() -> Serves<Arc<Streaming>> {
    let said: Vec<Kind> = wire::EventKind::ALL
        .iter()
        .map(|event| event.kind())
        .collect();
    Serves::new().get(PATH, stream, &said)
}

/// Answer a request to listen.
///
/// A stream held open is a request that has not finished, not a request that was
/// never made, so it meets the same admission every other request does. Checked
/// here rather than left to whoever assembles the tree: this route brings its own
/// state and can therefore be merged outside the layer that guards the rest,
/// which is an assembly mistake that would otherwise leave it open.
pub async fn stream(
    state: State<Arc<Streaming>>,
    arrived: Option<axum::Extension<Arrived>>,
    headers: HeaderMap,
) -> Response<Body> {
    // Unpacked here rather than in the parameter list: CodeQL's axum model follows a
    // pattern unpacked there and used in a closure straight past the step that keeps
    // `State` from counting as request input, and reads the server's own paths as
    // a caller's.
    let State(streaming) = state;
    let arrived = arrived.map(|axum::Extension(arrived)| arrived);
    let knocking =
        crate::admission::knocking(&streaming.reading, &headers, &streaming.token, arrived).await;
    if let Some(refused) = crate::router::refused(&knocking) {
        return refused;
    }
    let caller = match knocking {
        Knocking::Known(caller) => Some(caller),
        Knocking::Nobody
        | Knocking::Unconfirmed
        | Knocking::Changing
        | Knocking::Held(_)
        | Knocking::Exposed => None,
    };
    if let Err(refusal) = admitted(caller.is_some(), &headers, &streaming.bound) {
        return refusal.answered();
    }
    let seen = headers
        .get(LAST_EVENT_ID)
        .and_then(|seen| seen.to_str().ok())
        .map(str::to_owned);
    let staying = Staying {
        ctx: Arc::clone(&streaming.reading),
        token: Arc::clone(&streaming.token),
        headers,
        vouched: None,
        arrived,
        member: None,
        gathering: None,
    };
    // The operator's stream carries their whole view — the dashboard, every log line
    // they follow, what setup is doing — and nothing on it is narrowed to a member. A
    // member is handed a stream of their own instead, read for them alone.
    if let Some(source) = caller
        .as_ref()
        .and_then(|caller| Theirs::for_member(Arc::clone(&streaming.reading), caller))
    {
        return theirs(&streaming, source, seen.as_deref(), staying).await;
    }
    let hearing = caller.as_ref().map_or(Audience::Anyone, Audience::of);
    let listening = streaming
        .live
        .listening(seen.as_deref())
        .await
        .heard_as(hearing);
    // Asked for after the client is listening, so the gather it prompts is one
    // this client hears — which is what replaces whatever it still holds.
    streaming.live.nudge();
    held(listening, staying)
}

/// A household member's own stream: one kept beside this one for the run, gathering their
/// household row, their shelf and what they are playing while they listen, and saying
/// what is theirs alone to be told whether or not they do.
async fn theirs(
    streaming: &Streaming,
    source: Theirs,
    seen: Option<&str>,
    mut staying: Staying,
) -> Response<Body> {
    let member = source.member().to_owned();
    let (live, gathering) = streaming
        .live
        .theirs_gathered(&member, Arc::new(source))
        .await;
    let listening = live.listening(seen).await;
    staying.member = Some(member);
    staying.gathering = Some(gathering);
    live.nudge();
    held(listening, staying)
}

/// What a stream is asked, before each thing it says, to go on being said to.
///
/// Admission is a question about a moment, and a stream spans hours of them. A session
/// that expires, a password changed or taken away, a member removed: each is refused at
/// the next request, and a stream has no next request — so it is asked again here, and
/// ends at the first answer that is not yes.
///
/// Asked at most once a [`RECHECKED_EVERY`] rather than before every event: a stream
/// following a busy log says hundreds of things a minute, and asking before each would
/// read the password from disk as often. A yes stands until the next asking, so what
/// ends a session ends its stream within that long.
///
/// What it holds is what admission reads and nothing more. The stream itself is not
/// among it: a stream holding on to what it listens to would keep that open after
/// everything else had let it go, and would never hear that it had ended.
pub struct Staying {
    /// The context the rest of the surface dispatches through.
    ctx: Arc<Ctx>,
    /// This run's token.
    token: Arc<Token>,
    /// What the client carried when it opened the stream.
    headers: HeaderMap,
    /// Until when the last yes stands, where there has been one.
    vouched: Option<tokio::time::Instant>,
    /// The connection it opened the stream over.
    arrived: Option<Arrived>,
    /// The household member the stream was opened for, where it is a member's own.
    member: Option<String>,
    /// The gather feeding a member's own stream, held while the stream is.
    gathering: Option<Arc<Gathering>>,
}

impl Staying {
    /// Whether whoever opened the stream is still somebody it may be said to.
    async fn still(&mut self) -> bool {
        let asked = tokio::time::Instant::now();
        if self.vouched.is_some_and(|until| asked < until) {
            return true;
        }
        let still =
            match crate::admission::knocking(&self.ctx, &self.headers, &self.token, self.arrived)
                .await
            {
                // Still the person it was opened for: an operator's stream is never carried
                // on for somebody it would refuse, and a member's ends if whoever carries
                // its credential is no longer that member.
                Knocking::Known(caller) => match &self.member {
                    None => crate::serve::operator_only(&caller).is_none(),
                    Some(member) => caller.member() == Some(member.as_str()),
                },
                Knocking::Nobody
                | Knocking::Unconfirmed
                | Knocking::Changing
                | Knocking::Held(_)
                | Knocking::Exposed => false,
            };
        self.vouched = still.then(|| asked + RECHECKED_EVERY);
        still
    }
}

/// The stream, as a response a client holds open while it may.
#[must_use]
pub fn held(listening: Listening, staying: Staying) -> Response<Body> {
    let talking = futures_util::stream::unfold(
        (listening, staying),
        |(mut listening, mut staying)| async move {
            let said = listening.next().await?;
            if !staying.still().await {
                return None;
            }
            Some((Ok::<String, Infallible>(said), (listening, staying)))
        },
    );
    carrying(StatusCode::OK, STREAM, Body::from_stream(talking))
}
