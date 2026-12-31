//! What a write request asks for, and what becomes of it.
//!
//! An action is named, the name is turned into one of the core's own commands, and
//! the command is carried out or handed to the runtime. Which name reaches which
//! command lives in [`named`], what one of its arguments has to be before that
//! command can take it in `reading`, what a caller may say alongside it in
//! `asked`, and why one was turned away in `refused`; what is here is the route
//! itself and the one decision that belongs to none of them — when the answer
//! arrives.
//!
//! An action that reaches the container engine or the services runs for minutes,
//! and a request that waited for it would tie the work to a connection. So those
//! are answered with a name for the work instead, and the work runs somewhere the
//! connection cannot reach — a browser tab closed mid-repair takes nothing with
//! it. What that name is redeemed for lives in [`crate::jobs`], and so does the
//! other thing a name is for: a browser has no interruption to send, so releasing
//! the name is how an action that would otherwise run all afternoon is stopped. An
//! action that only reads and writes lemonfiber's own files is answered with its
//! outcome, because it has already finished by the time a reply could be.
//!
//! A request may carry a key naming the attempt it is, so that a client that heard
//! nothing back can send it again without the action running twice. What a second
//! send under the same key is answered with lives in [`again`].
//!
//! No payload is serialised here. An envelope renders itself, and the same
//! rendering answers the command line.

pub mod again;
mod asked;
mod named;
pub mod published;
mod reading;
mod refused;

use std::net::IpAddr;
use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, Uri};
use axum::response::Response;
use axum::{Extension, Json};
use lemonfiber_core::app::restore::Consent as RestoreConsent;
use lemonfiber_core::app::{
    AnnounceAction, Automating, Command, CrossSeedAction, Ctx, PlaybackStatsAction, Restoring,
    Setting, Waiting,
};
use lemonfiber_core::companion::Asked as Paired;
use lemonfiber_core::model::kind::{Kind, JOB};
use lemonfiber_core::notify::configuring::Asked as Notifying;
use lemonfiber_core::push::run::Asked as Pushing;
use lemonfiber_core::reconfigure::Yes;

use crate::admission::Caller;
use crate::entitled::{may, Door};
use crate::events::saying::Saying;
use crate::events::stepping::Stepping;
use crate::guard::Arrived;
use crate::jobs::Job;
use crate::read::rendered;
use crate::refusal::Refusal;
use crate::router::Serving;
use crate::routing::{Serves, Taking};
use crate::spoken::Audience;
use again::{Answer, Asked, Claim, Key};

pub use asked::{
    Arguments, Coded, Device, Disturbing, Handed, Only, Running, Timing, TAKES_AGREED,
    TAKES_AGREEMENT, TAKES_ALLOWANCE, TAKES_APPROVALS, TAKES_APPROVED, TAKES_ARCHIVE,
    TAKES_BACKENDS, TAKES_BUNDLING, TAKES_CAPABILITY, TAKES_CHECK, TAKES_CODE, TAKES_CONSENT,
    TAKES_CREDENTIAL, TAKES_DECLINED, TAKES_DEVICE, TAKES_DISRUPTION, TAKES_DOWNLOAD, TAKES_FILTER,
    TAKES_FORMS, TAKES_HIDDEN, TAKES_INTERRUPTING, TAKES_ITEM, TAKES_ITEM_ID, TAKES_KEPT,
    TAKES_KEY, TAKES_LANGUAGE, TAKES_LINE, TAKES_LOST, TAKES_MEDIA_TYPE, TAKES_NAME,
    TAKES_NARROWING, TAKES_NOW, TAKES_PASS, TAKES_PASSWORD, TAKES_PLUGIN, TAKES_POLICY,
    TAKES_PRESET, TAKES_PROGRESS, TAKES_REASON, TAKES_RECIPE, TAKES_REQUEST, TAKES_RUN,
    TAKES_SECRET, TAKES_SELECTING, TAKES_SERVICE, TAKES_SERVICES, TAKES_SETTINGS, TAKES_SHARING,
    TAKES_SOURCE, TAKES_STREAM, TAKES_TERM, TAKES_TIER, TAKES_TITLE, TAKES_TRACKER, TAKES_UNSEEN,
    TAKES_VALUE, TAKES_VALUES, TAKES_WAITING, TAKES_WISH, TAKES_WITH_CODE,
};
pub(crate) use named::carried as reached;
pub use named::{named, ByAKey, KEY_CALLABLE, OFFERED};
pub use refused::Refused;

/// When an action's answer arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answering {
    /// With the outcome, because the work is already done.
    Now,
    /// With a name for the work, which goes on reporting after this reply.
    Later,
}

/// Which of the two an action is.
///
/// The rule is where the work happens rather than how long it has taken before:
/// anything reaching the container engine or a service is a wait an operator
/// should be able to watch, and anything confined to lemonfiber's own files has
/// finished by the time a reply could be written.
///
/// A restore is both, and which it is turns on the one field that says whether it
/// writes. Unconfirmed it reads an archive's own account of itself and touches
/// nothing, which is the listing an operator is owed *before* deciding — so it
/// arrives now, because a listing behind a job name is a listing that arrives after
/// the moment it exists for.
///
/// A settings change is both too, on the one word that says whether it waits. Weighing
/// it reads the services, which is a moment; agreed to and asked to let what is still
/// coming down finish first, it is an hour, and a request held open for an hour is a request that
/// has already failed.
#[must_use]
pub const fn answering(command: &Command) -> Answering {
    match command {
        Command::ConfigSet(
            Setting {
                waiting: Waiting::Never,
                ..
            }
            | Setting {
                yes: Yes::Unsaid | Yes::Typed | Yes::Agreed,
                ..
            },
        )
        | Command::Quality(_)
        | Command::QualityMusic {
            yes: Yes::Unsaid, ..
        }
        | Command::Setup(_)
        // Handing a command to this machine's service manager reaches neither the
        // container engine nor a service: it writes one small file into the
        // operator's own account and asks the manager to read it. Behind a job name
        // the answer that matters — whether the machine says it is running it — would
        // arrive after the moment somebody was looking.
        | Command::Hosting(_)
        // Choosing what fills a capability writes one setting and its journal entry,
        // both lemonfiber's own files, and asks nothing of a service.
        | Command::Wiring(_)
        // A member's grant and progress are a few questions to the media server, and
        // a job's name is redeemed by the operator alone: behind one, the member would
        // never read the token their grant answers, and the operator would.
        | Command::Viewing(_)
        // A member's ask is a few questions to the request service, answered to the
        // member, who could not redeem a job's name.
        | Command::Wish(_)
        | Command::Notify(Notifying::Choose { .. })
        | Command::PushEndpoints(Pushing::Woken { .. })
        | Command::Companion(Paired::Certificate { .. })
        | Command::Restore(Restoring {
            consent: RestoreConsent::List,
            ..
        })
        | Command::Automations(
            Automating::CrossSeed(CrossSeedAction::Search)
            | Automating::Announce(AnnounceAction::Reload | AnnounceAction::Replay { .. })
            | Automating::PlaybackStats(PlaybackStatsAction::Backfill)
            | Automating::Watched(_),
        ) => {
            Answering::Now
        }
        _ => Answering::Later,
    }
}

/// An action refused, in the sentence that names what was asked for.
#[must_use]
pub fn declined(refused: &Refused) -> Response {
    refused.why().saying(refused.said())
}

/// Where every action is asked for, by its name in place of `{action}`.
pub const ACTION: &str = "/api/actions/{action}";

/// The route every action is asked for through.
///
/// Admission is not applied here. Whether a request may be answered at all is one
/// question for the whole surface, asked once above the whole tree, which is what
/// keeps an endpoint added later from arriving unguarded.
#[must_use]
pub fn routes() -> Serves<Serving> {
    Serves::new().post(ACTION, taken, Taking::Body, &answered_under())
}

/// Every kind an action may answer under: what each action's command answers with, and
/// the name of the work an action that outlives its request is started under.
pub(crate) fn answered_under() -> Vec<Kind> {
    OFFERED
        .iter()
        .filter_map(|action| reached(action, Arguments::naming_everything()).ok())
        .flat_map(|command| command.answered_under().iter().copied())
        .chain([JOB])
        .collect()
}

/// One action, carried out or refused.
async fn taken(
    State(serving): State<Serving>,
    caller: Caller,
    Path(action): Path<String>,
    arrived: Option<Extension<Arrived>>,
    headers: HeaderMap,
    uri: Uri,
    given: Result<Json<Arguments>, JsonRejection>,
) -> Response {
    if let Some(refused) = queried(&action, &uri) {
        return refused;
    }
    let key = match Key::carried(&headers) {
        Ok(key) => key,
        Err(why) => return why.answered(),
    };
    // What the reader could not take from the body is kept as the detail: which field
    // it did not know, or where the text stopped being JSON. The sentence stays this
    // surface's own, so a client reads one refusal whatever the parser tripped on.
    let given = match given {
        Ok(Json(given)) => given,
        Err(rejection) => {
            let why = Refusal::NotArguments;
            return why.answer(why.problem(why.said()).with_detail(rejection.body_text()));
        }
    };
    let asked = Asked::of(&action, &given);
    let ctx = asked_of(&serving.ctx, given.dry_run.rehearses());
    let password = given.password.clone();
    let command = match named(&action, given) {
        Ok(command) => arrived_from(command, arrived.map(|Extension(arrived)| arrived.from)),
        Err(why) => return declined(&why),
    };
    let ctx = match password {
        Some(Handed(password)) => Arc::new(crate::admission::typed(&ctx, password)),
        None => ctx,
    };
    // Ruled on above the fork rather than inside it, so an action handed to a job is
    // ruled on by the same sentence as one answered on the spot. A check that lived
    // in the immediate arm would leave the slow half of this door as the way round
    // the fast half.
    let command = match may(&caller, Door::Acting, command).granted() {
        Ok(command) => command,
        Err(refused) => return *refused,
    };
    let answered = match &command {
        Command::ConfigSet(_) | Command::QualityMusic { .. } if ctx.dry_run => Answering::Now,
        command => answering(command),
    };
    let job = match answered {
        Answering::Now => None,
        Answering::Later => match Job::mint(serving.own.random.as_ref()) {
            Some(job) => Some(job),
            None => return unnameable(),
        },
    };
    let carrying = Carrying {
        action,
        command,
        ctx,
        job,
        audience: Audience::of(&caller),
        by: caller.clone(),
    };
    let Some(key) = key else {
        return carrying.out(&serving).await.reply();
    };
    let at = (serving.own.clock.now(), serving.ctx.settings.resending());
    let slot = match serving.answered.claim(&caller, key, asked, at).await {
        // Handed to the runtime rather than awaited here, so the attempt is carried out
        // and its answer kept even when the client that sent it has stopped listening —
        // which is the moment it sends the same action again.
        Claim::First(slot) => {
            let answered = Arc::clone(&serving.answered);
            let work = tokio::spawn(async move { carrying.out(&serving).await });
            let filling = Arc::clone(&slot);
            tokio::spawn(async move { answered.settle(&filling, work).await });
            slot
        }
        Claim::Again(slot) => slot,
        Claim::Otherwise => return Refusal::IdempotencyKeyReused.answered(),
    };
    slot.wait().await.reply()
}

/// The refusal of an action taking a secret's value that was asked with a query, which is
/// not read: the value is taken from the request's body alone, so it never sits in an
/// address something on the way may keep.
fn queried(action: &str, uri: &Uri) -> Option<Response> {
    if !TAKES_SECRET.contains(&action) || uri.query().is_none() {
        return None;
    }
    let why = Refusal::NotArguments;
    Some(why.answer(why.problem(why.said()).with_detail(
        "This action reads a secret's value from the request's body alone, so a request \
         asking it with a query is refused before the query is read.",
    )))
}

/// `command`, asked from `from` where a password it carries is counted against it.
fn arrived_from(command: Command, from: Option<IpAddr>) -> Command {
    match command {
        Command::Companion(Paired::Certificate { agreement, .. }) => {
            Command::Companion(Paired::Certificate { agreement, from })
        }
        other => other,
    }
}

/// An action ruled on and ready to be carried out.
struct Carrying {
    /// The action as it was named.
    action: String,
    /// The command it reached.
    command: Command,
    /// The run it is carried out in.
    ctx: Arc<Ctx>,
    /// The name the work runs under, where it is answered with one.
    job: Option<Job>,
    /// Who the answer is worded for.
    audience: Audience,
    /// Whose request it is, which a job it is handed to is answered to.
    by: Caller,
}

impl Carrying {
    /// Carry it out, or hand it to the runtime under its name.
    async fn out(self, serving: &Serving) -> Answer {
        match self.job {
            None => Answer::Now(rendered(&self.ctx, self.command, self.audience).await),
            Some(job) => {
                let ctx = said_by(serving, &self.ctx, &job);
                serving
                    .jobs
                    .start(&job, &self.action, self.command, ctx, &self.by)
                    .await;
                Answer::Later(job, self.action)
            }
        }
    }
}

/// The run an action is carried out in: the surface's own, or a rehearsal of it.
///
/// A rehearsal is the same run with one thing changed, so it is a copy of the
/// surface's context rather than a second one built beside it: every port is shared,
/// and what the command reports and what it refuses to rehearse is decided by the
/// core exactly as it is for the command line's `--dry-run`.
pub(crate) fn asked_of(serving: &Arc<Ctx>, rehearsing: bool) -> Arc<Ctx> {
    if rehearsing {
        Arc::new(serving.as_ref().clone().rehearsing())
    } else {
        Arc::clone(serving)
    }
}

/// The run a job's work is carried out in: the action's own, with what it says
/// on the stream carrying the job's name.
///
/// A wait and a walk say their lines through the context they run against, so the
/// name goes in there rather than through every place that says something. A copy,
/// as a rehearsal is, so nothing another request runs against learns of this job.
fn said_by(serving: &Serving, ctx: &Ctx, job: &Job) -> Arc<Ctx> {
    let (steps, carrying) = Stepping::for_job(Arc::clone(&serving.live), job.as_str());
    tokio::spawn(carrying.carrying());
    Arc::new(
        ctx.clone()
            .with_narrator(Arc::new(Saying::for_job(
                Arc::clone(&serving.live),
                job.as_str(),
            )))
            .with_steps(Arc::new(steps)),
    )
}

/// Work that could not be named, and therefore was not begun.
///
/// A job with no name is work nothing could ever be told about, so there is
/// nothing here to fall back to. Shared with the one long-running request that is
/// asked for as a read, because a name it cannot mint stops it in the same way.
pub(crate) fn unnameable() -> Response {
    Refusal::NoJobName.answered()
}
