//! Where the endpoints are put together, and what every one of them meets first.
//!
//! One router, so a request reaching any endpoint has already passed the same
//! guard. The check is a layer over the whole tree rather than a line each
//! handler remembers to write, which means an endpoint added later is guarded by
//! having been added rather than by whoever added it having read this.
//!
//! What each part of the surface answers is declared beside that part. This only
//! assembles them, and holds the one thing all of them are handed.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, HeaderMap};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::Router;
use lemonfiber_core::app::Ctx;
use lemonfiber_ports::random::Random;
use lemonfiber_ports::time::Clock;

use crate::actions::again::Answered;
use crate::admission::{waking, Knocking};
use crate::events::live::Live;
use crate::events::Streaming;
use crate::guard::{Arrived, Binding, Presented, Token, TOKEN_HEADER};
use crate::jobs::Jobs;
use crate::read::kept::Kept;
use crate::refusal::Refusal;
use crate::routing::{Commanding, Rehearsable, Route, Serves};
use crate::serve::admitted;
use crate::spoken::{for_audience, Audience};

/// What every handler is given.
///
/// The context is the same one the command line runs against, so an endpoint
/// reaches the outside world through the ports a command does rather than
/// through anything of its own.
#[derive(Clone)]
pub struct Serving {
    /// The world a command runs against.
    pub ctx: Arc<Ctx>,
    /// The secret minted for this run, which every request must carry.
    pub token: Arc<Token>,
    /// Where this server is listening, as much of it as a request must name.
    pub bound: Binding,
    /// The work this run started, which the actions that take minutes are named
    /// and left to run under.
    pub jobs: Jobs,
    /// The one stream, for the work whose output arrives while it runs.
    ///
    /// The same stream the events route serves from its own state, shared rather
    /// than gathered again: what an endpoint needs here is the ability to *say*,
    /// which is what a follow's lines and a wait's words both need, and two
    /// streams would be two orders for one run of events.
    pub live: Arc<Live>,
    /// The household each member read last, handed back to them for a few seconds.
    pub kept: Arc<Kept>,
    /// What each attempt at an action sent under a key was answered with, so the same
    /// attempt sent again is answered the same and not carried out twice.
    pub answered: Arc<Answered>,
    /// The clock and the randomness this surface holds of its own.
    pub own: Own,
}

/// What the web surface holds of its own rather than reaching into the core for: the
/// clock it dates what it keeps by, and the randomness it draws job ids from.
#[derive(Clone)]
pub struct Own {
    /// What time it is, as this surface reads it.
    pub clock: Arc<dyn Clock>,
    /// Where a job id is drawn from. The operating system's CSPRNG in a run: whoever
    /// guesses a job id reads that job's answer, so an id must not be guessable.
    pub random: Arc<dyn Random>,
}

impl Serving {
    /// What a run hands its handlers, with what it remembers between requests empty.
    ///
    /// The households kept for members and the answers kept for actions sent again
    /// are this run's own, so a run begins with neither.
    #[must_use]
    pub fn for_run(
        ctx: Arc<Ctx>,
        token: Arc<Token>,
        bound: Binding,
        jobs: Jobs,
        live: Arc<Live>,
        own: Own,
    ) -> Self {
        Self {
            ctx,
            token,
            bound,
            jobs,
            live,
            kept: Arc::default(),
            answered: Arc::default(),
            own,
        }
    }
}

impl Commanding for Serving {
    fn ctx(&self) -> &Ctx {
        &self.ctx
    }
}

impl Rehearsable for Serving {
    fn rehearsed(&self) -> Self {
        Self {
            ctx: crate::actions::asked_of(&self.ctx, true),
            ..self.clone()
        }
    }
}

/// Every endpoint this surface answers, behind the guard they share.
///
/// Routes are merged before the layer is applied, so the guard wraps every route
/// declared here: an endpoint added beside the others is guarded by having been
/// added, rather than by anyone remembering to wrap it.
///
/// What it does **not** wrap is a path under `/api/` that no route here declares.
/// This router is merged under the app's fallback, and axum keeps one fallback per
/// tree, so an unmatched path is answered by [`crate::frontend::page`] — which
/// refuses to hand a page to anything under `/api/` and returns a plain absence
/// instead. That absence is deliberate and argued where it is written; the cost of
/// it is that an unauthenticated caller can tell a path that exists from one that
/// does not, since the first answers `403` and the second `404`. The endpoints are
/// named in the contract every SDK is generated from, so what that reveals is
/// already published — but it is not nothing, and this said the opposite until a
/// test asked the composed surface rather than this function.
///
/// The stream is merged here too, after the state the rest share and before the
/// layer, even though it carries its own state and checks admission itself. Its
/// own check is what makes it safe today; being inside the layer is what makes
/// the next route added beside it guarded by having been added.
///
/// **One path is let through the token half of that layer**, and it is the door a
/// password is exchanged at: a caller with a password and nothing else carries no
/// token by definition, so demanding one would close the only way in that does not
/// begin at this machine's own terminal. It is named here rather than merged outside
/// the layer, because a second tree merged beside this one takes the fallback with
/// it — and this tree's fallback is what refuses a path under `/api/` that nothing
/// serves, so an unauthenticated caller cannot map the surface by watching a status
/// change. The other half of the guard still applies to it, and a test holds the
/// whole surface to exactly one path being reachable without a token.
pub fn routes(serving: Serving, streaming: Arc<Streaming>) -> Router {
    let endpoints = endpoints()
        .with_state(serving.clone())
        .merge(crate::events::routes(streaming))
        // Set after every route is merged, because it reaches only the routes already
        // declared: a path this surface answers, asked with a method it does not, is a
        // refusal like any other and carries its code rather than an empty body.
        .method_not_allowed_fallback(|| async { Refusal::WrongMethod.answered() })
        .route_layer(middleware::from_fn(crate::faulted::named));
    endpoints.layer(middleware::from_fn_with_state(serving, guarded))
}

/// Every endpoint but the stream, each routed and listed by the one declaration.
fn endpoints() -> Serves<Serving> {
    crate::read::routes()
        .merge(crate::actions::routes())
        .merge(crate::jobs::routes())
        .merge(crate::setup::routes())
        .merge(crate::admission::routes())
        .merge(crate::keys::routes())
        .merge(crate::device_keys::routes())
        .merge(crate::push_endpoints::routes())
        .merge(crate::notify_events::routes())
        .merge(crate::metrics_query::routes())
        .merge(crate::capabilities::routes())
}

/// Every route [`routes`] serves, the stream's included, by path and then by method.
#[must_use]
pub fn served() -> Vec<Route> {
    let mut every: Vec<Route> = endpoints()
        .routes()
        .iter()
        .chain(crate::events::served().routes())
        .cloned()
        .collect();
    every.sort_by(|one, other| {
        (one.path, one.method.as_str()).cmp(&(other.path, other.method.as_str()))
    });
    every
}

/// The paths that open without a credential: the sign-in door, where a caller holding a
/// password and nothing else carries none by definition, the door a member signs in at by
/// a code, holding nothing yet but the handle the core gave them, the door a key minted as a claim
/// is collected at, by a program holding nothing but the claim. The doors
/// [`for_the_stack`] open the same way, to a service holding nothing but the key the core
/// minted for it.
const DOORS: [&str; 3] = [
    crate::admission::SESSION,
    crate::admission::coded::CODE,
    crate::keys::COLLECTING,
];

/// Whether `path` is a door a service of the stack reaches the core at: where one tells it
/// what happened, and where a renderer reads the metrics store. A container reaches both on
/// the listener of its own, and this surface answers them only at the address the operator
/// wrote down for them.
fn for_the_stack(path: &str) -> bool {
    path == crate::notify_events::EVENTS || crate::metrics_query::reads_the_store(path)
}

/// What a request at one of [`for_the_stack`]'s doors is refused with, where it is: this
/// surface has no such door where the operator wrote down no address for it, and answers it
/// by the host that address names and by no page.
fn unaddressed(ctx: &Ctx, headers: &HeaderMap) -> Option<Refusal> {
    let Some(written) = ctx.settings.events_address.as_deref() else {
        return Some(Refusal::NoEndpoint);
    };
    let said = |name: header::HeaderName| headers.get(name).and_then(|value| value.to_str().ok());
    (!crate::guard::told_at(said(header::HOST), said(header::ORIGIN), written))
        .then_some(Refusal::Elsewhere)
}

/// Let a request through, or turn it away before a handler runs.
async fn guarded(State(serving): State<Serving>, request: Request, next: Next) -> Response {
    let for_the_stack = for_the_stack(request.uri().path());
    let unaddressed = for_the_stack
        .then(|| unaddressed(&serving.ctx, request.headers()))
        .flatten();
    if let Some(refusal) = unaddressed {
        return refusal.answered();
    }
    // The one path that opens without a token, because a caller holding a password
    // and nothing else carries none by definition. The other half of the guard still
    // applies to it below, which is what stops a page the operator happens to be
    // visiting from posting guesses at it.
    let arrived = request.extensions().get::<Arrived>().copied();
    let wake = woken(&request, &serving.bound);
    if wake.is_some()
        && request.method() == axum::http::Method::POST
        && !waking::asked_by_the_surface(request.headers())
    {
        return Refusal::WakeUnasked.answered();
    }
    let knocking = match wake.clone() {
        Some(wake) => crate::admission::knocking_by_wake(&serving.ctx, wake, arrived).await,
        None => {
            crate::admission::knocking(&serving.ctx, request.headers(), &serving.token, arrived)
                .await
        }
    };
    // Said as what it is, rather than folded into the silence below. The sign-in door
    // stays open to all of them, since none is about the password offered there: a
    // media server coming back is all it takes for somebody it could not vouch for.
    let at_the_door = for_the_stack || DOORS.contains(&request.uri().path());
    if !at_the_door {
        crate::faulted::checked(&serving.ctx, &knocking);
        if let Some(refused) = refused(&knocking) {
            return refused;
        }
    }
    let caller = match knocking {
        Knocking::Known(caller) => Some(caller),
        Knocking::Nobody
        | Knocking::Unconfirmed
        | Knocking::Changing
        | Knocking::Held(_)
        | Knocking::Exposed => None,
    };
    let known = at_the_door || caller.is_some();
    let addressed = if for_the_stack {
        Ok(())
    } else {
        admitted(known, request.headers(), &serving.bound)
    };
    match addressed {
        Ok(()) => {
            // Carried on the request rather than looked up again, so a handler
            // asking who this is gets the answer the guard actually admitted
            // rather than a second reading that could disagree with it.
            let mut request = request;
            let presented = request
                .headers()
                .get(TOKEN_HEADER)
                .and_then(|value| value.to_str().ok())
                .map(|value| Presented(value.to_owned()));
            let audience = caller.as_ref().map_or(Audience::Operator, Audience::of);
            if let Some(caller) = caller {
                request.extensions_mut().insert(caller);
                if let Some(presented) = presented {
                    request.extensions_mut().insert(presented);
                }
            }
            let answered = for_audience(audience, next.run(request).await);
            crate::faulted::heard(&serving.ctx, audience, &answered);
            answered
        }
        Err(refusal) if wake.is_some() => waking::cleared(refusal.answered()),
        Err(refusal) => refusal.answered(),
    }
}

/// The wake secret a request's cookie carries, where it is one of the two a wake secret
/// may admit, it carries no credential header, and it says it came from the surface
/// itself. Every other request reads no cookie.
fn woken(request: &Request, at: &Binding) -> Option<String> {
    let headers = request.headers();
    let asked = headers.get(TOKEN_HEADER).is_none()
        && waking::wakeable(request.method(), request.uri().path())
        && waking::from_the_surface(headers, at);
    asked.then(|| waking::carried(headers)).flatten()
}

/// The refusal a knock is answered with before anything else is asked, where it is one
/// that is not simply nobody.
///
/// Each is said as what it is. Somebody whose household could not be asked has not been
/// turned away. A key held back by the wait guessing has earned is told how long is
/// left, in the header a client already reads. A key sent in the clear from another
/// machine is told to come back over the connection its pin verifies, which no other
/// key would help with.
pub(crate) fn refused(knocking: &Knocking) -> Option<Response> {
    match knocking {
        Knocking::Unconfirmed => Some(for_audience(
            Audience::Household,
            crate::refusal::unconfirmed(),
        )),
        Knocking::Changing => Some(for_audience(
            Audience::Household,
            crate::read::went_wrong(&lemonfiber_core::screening::changing()),
        )),
        Knocking::Held(seconds) => Some(crate::read::went_wrong(
            &lemonfiber_core::app::admitting::Caller::held(std::time::Duration::from_secs(
                *seconds,
            )),
        )),
        Knocking::Exposed => Some(Refusal::KeyInTheClear.answered()),
        Knocking::Known(_) | Knocking::Nobody => None,
    }
}
