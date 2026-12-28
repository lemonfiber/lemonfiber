//! The reads: one endpoint per question a command already answers, plus
//! the ones that answer with something other than a value.
//!
//! Nothing here serialises anything. An endpoint turns its path and its query
//! into the command a person would type, hands that to the dispatcher the
//! command line hands it to, and answers with the envelope that command renders.
//! The two surfaces therefore cannot say different things about the same stack,
//! because there is only one rendering and both of them read it.
//!
//! Query parameters are the commands' own flags. A read takes only the flags
//! that read: narrowing a diagnosis is a parameter here, while accepting a
//! warning or running the checks that disturb a running system changes something
//! and belongs where changes are asked for.
//!
//! Which command a read reaches is [`crate::read::table`]'s, named by the path it is
//! served at, so another surface can ask for the same read by the same name and
//! reach the same command. What a read takes is named there too, beside the
//! command, so one place refuses a parameter no read takes — including on the
//! reads that take nothing at all. What is left here is the carrying out: one route
//! per name in that table, and the reads that answer with a stream or a file.

mod bundle;
pub mod kept;
mod logs;
mod pictures;
pub mod published;
pub mod table;

use std::net::IpAddr;

use axum::body::Body;
use axum::extract::{Path, RawQuery, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Extension;
use lemonfiber_core::app::{dispatch, Command, Ctx, Doorway, Outcome};
use lemonfiber_core::household::Told;
use lemonfiber_core::model::kind::ERROR;
use lemonfiber_core::model::Envelope;
use lemonfiber_error::{Code, Problem};

use crate::admission::{Caller, RETRY_AFTER};
use crate::entitled::{may, Door};
use crate::guard::Arrived;
use crate::read::table::{named, wanted, Wanted, METRICS_DASHBOARD, OFFERED, TITLE};

/// The reads whose path names what they read, each routed apart to take it.
const NAMED_IN_THE_PATH: [&str; 2] = [TITLE, METRICS_DASHBOARD];
use crate::refusal::{Refusal, UNRENDERED};
use crate::router::Serving;
use crate::routing::Serves;
use crate::serve::{answered, carrying, JSON};
use crate::spoken::{Audience, Met};

/// The status a read that this machine could not answer is refused with.
///
/// The body is still the envelope, because a caller that asked for something it
/// could parse asked about the failures most of all.
const FAILED: StatusCode = StatusCode::INTERNAL_SERVER_ERROR;

/// The reads this surface answers: every read [`OFFERED`] names, each carried out by
/// `reading` under its own name, and the ones that answer with something other than
/// an envelope.
#[must_use]
pub fn routes() -> Serves<Serving> {
    OFFERED
        .iter()
        .filter(|read| !NAMED_IN_THE_PATH.contains(read))
        .fold(Serves::new(), |serves, &read| {
            serves.get(
                read,
                move |State(serving): State<Serving>,
                      caller: Caller,
                      arrived: Option<Extension<Arrived>>,
                      RawQuery(query): RawQuery| async move {
                    let from = arrived.map(|Extension(arrived)| arrived.from);
                    reading(&serving, &caller, read, query.as_deref(), from).await
                },
                &published::answering(read),
            )
        })
        .get(TITLE, title, &published::answering(TITLE))
        .get(
            METRICS_DASHBOARD,
            dashboard,
            &published::answering(METRICS_DASHBOARD),
        )
        .merge(logs::routes())
        .merge(bundle::routes())
        .merge(pictures::routes())
}

/// One title, named in the path, carried out as every other read is.
async fn title(
    State(serving): State<Serving>,
    caller: Caller,
    Path(id): Path<String>,
    RawQuery(query): RawQuery,
) -> Response {
    match wanted(TITLE, query.as_deref()) {
        Ok(given) => {
            let given = Wanted {
                title: Some(id),
                ..given
            };
            answering(&serving, &caller, TITLE, given, None).await
        }
        Err(problem) => went_wrong(&problem),
    }
}

/// One dashboard, named in the path, carried out as every other read is.
async fn dashboard(
    State(serving): State<Serving>,
    caller: Caller,
    Path(name): Path<String>,
    RawQuery(query): RawQuery,
) -> Response {
    match wanted(METRICS_DASHBOARD, query.as_deref()) {
        Ok(given) => {
            let given = Wanted {
                dashboard: Some(name),
                ..given
            };
            answering(&serving, &caller, METRICS_DASHBOARD, given, None).await
        }
        Err(problem) => went_wrong(&problem),
    }
}

/// Carry out the read a name reaches, or say why it cannot be.
///
/// Every endpoint below arrives here with its own name and the query string as it
/// arrived, so the name a path is served under, what may be said alongside it and
/// the command it comes to are one decision made in one place rather than one
/// made per route.
pub(crate) async fn reading(
    serving: &Serving,
    caller: &Caller,
    read: &str,
    query: Option<&str>,
    from: Option<IpAddr>,
) -> Response {
    match wanted(read, query) {
        Ok(given) => answering(serving, caller, read, given, from).await,
        Err(problem) => went_wrong(&problem),
    }
}

/// Carry out the read a name reaches with what it was given, or say why it cannot be.
async fn answering(
    serving: &Serving,
    caller: &Caller,
    read: &str,
    given: Wanted,
    from: Option<IpAddr>,
) -> Response {
    match named(read, given).map(|command| arrived_from(command, from)) {
        // Ruled on between naming the command and carrying it out, so what is
        // carried out is what this caller may have — narrowed where they may have
        // part of it, and nothing where it is not theirs at all.
        Ok(command) => match may(caller, Door::Reading, command).granted() {
            Ok(command) => granted(serving, caller, command).await,
            Err(refused) => *refused,
        },
        Err(why) => why.answered(),
    }
}

/// What a read the caller may have answers.
async fn granted(serving: &Serving, caller: &Caller, command: Command) -> Response {
    match command {
        // A member's household is the operator's whole reading narrowed to them,
        // so it is kept a few seconds rather than read again at every asking —
        // whether the member asked with their session or with a key of theirs.
        Command::Household { .. } => match caller.member() {
            Some(id) => {
                serving
                    .kept
                    .read(serving.own.clock.now(), &serving.ctx, id, command)
                    .await
            }
            None => carried_out(&serving.ctx, command).await,
        },
        // A page reads this again and again, and a service that refuses a password counts
        // every time it is asked about it.
        Command::Doctor(_) => rendered(
            &serving.ctx.clone().by_itself(),
            command,
            Audience::of(caller),
        )
        .await
        .response(),
        command => rendered(&serving.ctx, command, Audience::of(caller))
            .await
            .response(),
    }
}

/// `command`, asked from `from` where that is part of its answer.
fn arrived_from(command: Command, from: Option<IpAddr>) -> Command {
    match command {
        Command::FrontDoor(doorway) => Command::FrontDoor(Doorway { from, ..doorway }),
        other => other,
    }
}

/// Carry out a command and answer with the envelope it renders.
///
/// The three calls a machine-readable command line makes, in the order it makes
/// them, so the bytes a caller reads here are the bytes it would have piped.
pub async fn carried_out(ctx: &Ctx, command: Command) -> Response {
    rendered(ctx, command, Audience::Operator).await.response()
}

/// Carry out a command, and the status and envelope it is answered with, worded for
/// `audience`.
pub(crate) async fn rendered(ctx: &Ctx, command: Command, audience: Audience) -> Reply {
    answered_for(dispatch(command, ctx).await, audience)
}

/// What a command came to, worded for `audience`.
pub(crate) fn answered_for(answered: Result<Outcome, Box<Problem>>, audience: Audience) -> Reply {
    match answered {
        Ok(outcome) => {
            let Told { outcome, fault } = audience.outcome(outcome);
            Reply {
                met: fault,
                ..Reply::of(StatusCode::OK, outcome.envelope().to_json())
            }
        }
        Err(problem) => Reply {
            met: audience.fault(&problem),
            ..failed(&audience.problem(&problem))
        },
    }
}

/// What a command carried out already came to, as the response the operator is answered with.
pub(crate) fn rendered_answer(answered: Result<Outcome, Box<Problem>>) -> Response {
    answered_for(answered, Audience::Operator).response()
}

/// A command's answer: its status, its envelope, and how many seconds a caller it refused
/// is told to wait before trying again, where its refusal's code says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The status it is answered at.
    pub status: StatusCode,
    /// The envelope it is answered with.
    pub body: Option<String>,
    /// How many seconds to wait before trying again, where the refusal says.
    pub retry_after: Option<u64>,
    /// The fault of the stack it tells a household member of, where it does.
    pub met: Option<Code>,
}

impl Reply {
    /// `body` at `status`, saying nothing about trying again.
    #[must_use]
    pub const fn of(status: StatusCode, body: Option<String>) -> Self {
        Self {
            status,
            body,
            retry_after: None,
            met: None,
        }
    }

    /// It as a response, carrying `Retry-After` where it says how long to wait.
    #[must_use]
    pub fn response(&self) -> Response {
        let mut response = enveloped(self.status, self.body.clone());
        if let Some(seconds) = self.retry_after {
            response
                .headers_mut()
                .insert(RETRY_AFTER, axum::http::HeaderValue::from(seconds));
        }
        if let Some(code) = self.met {
            response.extensions_mut().insert(Met(code));
        }
        response
    }
}

/// The failure a command reported, as the status and envelope it is answered with.
fn failed(problem: &Problem) -> Reply {
    Reply {
        retry_after: problem.retry_after,
        ..Reply::of(refusing(problem), Envelope::new(ERROR, problem).to_json())
    }
}

/// The failure a command reported, in the envelope machine-readable output gives
/// it, at the status the refusal warrants.
pub(crate) fn went_wrong(problem: &Problem) -> Response {
    crate::spoken::refused(refusing(problem), problem.clone())
}

/// The status a refusal warrants.
///
/// The body is the envelope whichever it is — a caller that asked for something it
/// could parse asked about the refusals most of all — so the status is the only
/// thing that tells them apart, and they are worth telling apart: a browser
/// answered 500 for a word this product does not explain would go on retrying
/// what cannot succeed, and would have to word its message so as to be true of a
/// broken stack as well.
///
/// Read from the code rather than decided here. Each code is declared with its
/// status in the registry; a list of codes kept on this side would be a second
/// place to remember, and a code added later would answer wrongly until somebody
/// thought to come back.
///
/// The two a caller can act on are told apart the way the write surface tells its
/// own apart: what a request *named* and this product does not have is absent,
/// and how a request *asked* is bad. Work that stopped because other work held the
/// stack is a conflict, which a caller can offer again once that work is done, and
/// never this product failing. Every surface that answers with a problem
/// reads this one, so a single refusal cannot carry two statuses depending on
/// which door it arrived through.
pub(crate) fn refusing(problem: &Problem) -> StatusCode {
    answered_with(problem.code)
}

/// The status a problem carrying `code` is answered with: the one the code is
/// declared with, or a failure of this surface where that is not a status at all.
pub(crate) fn answered_with(code: Code) -> StatusCode {
    StatusCode::from_u16(code.status()).unwrap_or(FAILED)
}

/// A rendered envelope as a response, at the status the answer warrants.
///
/// Built by [`answered`], which is where a body this surface produces is given
/// its headers; only the status differs, since a command that could not be
/// carried out is not a successful read.
///
/// A payload that could not be rendered is answered as the refusal saying so. The
/// absent arm is reachable only by being called with one, because these payloads are
/// plain data — which is why this is offered rather than kept private.
#[must_use]
pub fn enveloped(status: StatusCode, rendered: Option<String>) -> Response {
    let Some(body) = rendered else {
        return carrying(Refusal::Unrenderable.status(), JSON, Body::from(UNRENDERED));
    };
    let mut response = answered(body);
    *response.status_mut() = status;
    response
}

#[cfg(test)]
mod tests;
