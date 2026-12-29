//! Moving the stack onto the versions this build pins.
//!
//! Two answers from one request. Unconfirmed it says what would change — the version
//! each service stands on, the version it would move to, how large the step is, and
//! that a step which migrates state is one nothing walks back. Confirmed it takes
//! those steps, one service at a time, behind a backup.
//!
//! The order the confirmed half runs in is the whole of its safety, and each part of
//! it exists because the one before it can fail: what is still downloading is asked
//! about before anything stops, the disk is measured before anything is pulled, the
//! backup is taken before anything opens its state on a newer binary, and each
//! service is proven to answer before the next one is touched. A run that failed
//! part-way says exactly which services moved and which did not, because the
//! alternative is an operator guessing at a half-migrated stack.
//!
//! What each of those steps *is* lives where it already lived — the transfers with
//! the teardown that first had to ask about them, the disk with the reckoning, the
//! capture with the archive. Nothing here is a second implementation of any of them.

pub(crate) mod moving;
mod offering;
mod resting;
mod staging;
mod stopping;
pub use moving::Moved;
pub(crate) use staging::OPERATION;

use lemonfiber_manifest::Manifest;
use serde::Serialize;

use crate::error::{Code, Diagnose, Problem, Remedy, State};
use crate::migration::{pins, Ours};
use crate::model::StackEdit;
use crate::plural::s;
use crate::update::{self, Applied, Change, State as Standing};

use crate::app::engine::{in_flight, untold, InFlightReport, Unfinished, Unread};
use crate::app::{Ctx, Waiting};
use crate::error::codes::update::{
    BACKUP_NOT_MADE, CAPTURE_LEFT_IT_DOWN, NOT_CHECKED, NO_SUCH_SERVICE, STILL_TRANSFERRING,
};

/// Each refusal of an update a client branches on by its code, beside the one for an offer that
/// has moved.
pub const REFUSALS: [Code; 2] = [NO_SUCH_SERVICE, STILL_TRANSFERRING];

/// What was asked of an update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The one service to move, or every one of them where absent.
    pub service: Option<String>,
    /// Whether the operator agreed to the steps being taken.
    pub confirm: bool,
    /// What becomes of anything still downloading.
    pub underway: Underway,
    /// The offer a rehearsal answered, where the update carries one back: refused where
    /// the steps it would take, or the services it would stop, are no longer those. None
    /// acts as without one.
    pub offer: Option<String>,
    /// Every approval the moves in place on offer list, given apart from the offer, each
    /// as its install's reading names it.
    pub approved: Vec<String>,
}

/// Whether an update goes ahead over what is still coming down.
///
/// Read from the bare flag a surface carries: `--interrupt` on a command line and an
/// `interrupt` in a request body.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "bool")]
pub enum Interrupting {
    /// It was not told to.
    #[default]
    Never,
    /// Each download is interrupted.
    TheDownloads,
}

impl From<bool> for Interrupting {
    fn from(interrupts: bool) -> Self {
        if interrupts {
            Self::TheDownloads
        } else {
            Self::Never
        }
    }
}

/// What a confirmed update does about what is still coming down, which stopping the stack
/// for the backup would interrupt.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Underway {
    /// Nothing was said: the run is refused, naming each and both ways out.
    #[default]
    Unsaid,
    /// Let each finish first.
    Finishes,
    /// Interrupt each.
    Interrupted,
}

impl Underway {
    /// What asking to `wait` and asking to `interrupt` come to, a wait asked for standing
    /// before an interruption.
    #[must_use]
    pub const fn asked(wait: Waiting, interrupt: Interrupting) -> Self {
        match (wait, interrupt) {
            (Waiting::ForTheDownloads, _) => Self::Finishes,
            (Waiting::Never, Interrupting::TheDownloads) => Self::Interrupted,
            (Waiting::Never, Interrupting::Never) => Self::Unsaid,
        }
    }
}

/// What updating the stack would change, or what a run of it came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "StackUpdateReport")]
pub struct Report {
    /// The one word the run comes to.
    pub state: Standing,
    /// What would move, and what taking each step means.
    pub changes: Vec<Change>,
    /// What the download clients are still working on, named so an operator can
    /// tell whether the thing they have been waiting for is among them.
    pub in_flight: Vec<String>,
    /// Each download client that did not say what it is downloading, which counts as one still
    /// downloading.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub in_flight_unread: Vec<Unread>,
    /// Each download the run interrupted, as it was asked to, named as `in_flight` names
    /// one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interrupted: Vec<String>,
    /// Each download client the run stopped, as it was asked to, that had not said what it was
    /// downloading.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interrupted_unread: Vec<Unread>,
    /// Each running service the update stops and starts again, counted in [`Self::offer`]: every
    /// one while its backup is made, the updated ones among them, and where it makes none each a
    /// move in place takes the place of.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interrupts: Vec<String>,
    /// The one of [`Self::interrupts`] that answers at the household's names, where one does:
    /// none of them answers while it is stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    /// Whether the update makes a backup before anything moves, or would once confirmed:
    /// everything running stops for as long as that takes.
    pub backs_up: bool,
    /// Whether the steps were agreed to, or only shown.
    pub confirmed: bool,
    /// Where the backup taken before anything moved was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup: Option<String>,
    /// Stack files the operator had edited, left as they set them rather than
    /// overwritten with this build's own, each with the change that was held back.
    pub stack_edits: Vec<StackEdit>,
    /// What became of each service the run reached, in the order it reached them.
    pub applied: Vec<Applied>,
    /// Why the stack is not as the run found it, where it is not.
    ///
    /// Two runs end that way and an operator has the same thing to do about either:
    /// one that met a service which would not come back and stopped there, and one
    /// where every step succeeded and the stack would not start again afterwards.
    /// The second is not a failure of the update — `state` still says `Updated`,
    /// because it is — but the stack came down for the capture and something has to
    /// say that it is still down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub halted: Option<String>,
    /// Each service a change moves that the stack holds back, so the run moved none of
    /// them: each stays a change the next update offers, and its first start runs it on
    /// the release it is pinned to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<String>,
    /// Each service the run stopped for the backup that its last start did not bring back,
    /// since the stack holds it back, with why: what it waits for, a proof owed it that did
    /// not hold, or that no fence or no egress can be written for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stayed_down: Vec<crate::model::Unran>,
    /// Each service the run had to start and stopped again, since it did not run before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_stopped: Vec<String>,
    /// What the release that brought these pins changed.
    ///
    /// The stack this would move to is the one this build carries, and the release
    /// that carried this build is what says why it moved. An operator weighing a
    /// stack update is weighing that, and being shown only which image numbers go up
    /// is being shown the arithmetic rather than the reason.
    pub changelog: crate::changelog::Notes,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
    /// The offer this answers: every step, from the release each service stands on to
    /// the one it would move to, and each service the update stops, named so that an update
    /// carrying it back takes those steps and stops those services or is refused.
    pub offer: String,
    /// The operator's overlay and every service it changes, where there is one: merged
    /// over the project this run would start, and held to nothing lemonfiber vets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unvetted: Option<crate::model::Unvetted>,
    /// Each part this release installs as a plugin that the stack still runs as its own
    /// service after this run, a move in place on offer, and each plugin still installed at
    /// another copy than this release's, an update of it on offer: a confirmed update takes
    /// both.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<crate::app::plugins::MoveOffered>,
    /// Each move in place and each update of a plugin this run took, or tried to take and
    /// could not, with why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<Moved>,
    /// Each of lemonfiber's own guards this run moved onto its plugin or brought to this
    /// release's copy of it, or would once confirmed, for good and with no yes of its own; one it could not move stays on
    /// offer and says why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<Moved>,
    /// Each step after the act that did not come through, with why and what to do about it. The
    /// act held and is not undone for it. Absent where every such step came through, where the
    /// act owed none, and on a rehearsal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsettled: Vec<crate::model::Unsettled>,
    /// Where the container engine keeps what the run pulled, as read before the pull:
    /// nothing for a run that pulled nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pulled_into: Option<crate::space::Room>,
    /// What first starting each service the run brought back that the stack held back,
    /// or that was owed a proof, came to: each claim, each part it could not claim and
    /// stopped again, under `unclaimed`, and each owed proof. Absent where it first
    /// started none.
    #[serde(flatten)]
    pub first: crate::model::FirstStart,
}

/// What the release carrying this build changed, as every update report says it.
///
/// One reading rather than one per constructor: a run that only proposed and a run
/// that applied are moving the stack onto the same pins, so they owe the same answer
/// about where those pins came from.
fn brought() -> crate::changelog::Notes {
    crate::changelog::notes(env!("CARGO_PKG_VERSION"))
}

impl Report {
    /// The one word the stack's own services come to, apart from what is installed beside
    /// them.
    #[must_use]
    pub fn services(&self) -> Standing {
        update::state(&self.changes, &self.applied)
    }

    /// What a run that changed nothing answers with.
    #[must_use]
    fn proposed(changes: Vec<Change>, in_flight: InFlightReport, confirmed: bool) -> Self {
        Self {
            rehearsed: false,
            state: update::state(&changes, &[]),
            changes,
            in_flight: named(&in_flight.downloads),
            in_flight_unread: in_flight.unread,
            interrupted: Vec::new(),
            interrupted_unread: Vec::new(),
            interrupts: Vec::new(),
            proxy: None,
            backs_up: false,
            confirmed,
            backup: None,
            stack_edits: Vec::new(),
            applied: Vec::new(),
            halted: None,
            held: Vec::new(),
            stayed_down: Vec::new(),
            left_stopped: Vec::new(),
            changelog: brought(),
            offer: String::new(),
            unvetted: None,
            moves: Vec::new(),
            moved: Vec::new(),
            guards: Vec::new(),
            unsettled: Vec::new(),
            pulled_into: None,
            first: crate::model::FirstStart::default(),
        }
    }
}

/// What updating would change, and — only when confirmed — the change itself.
///
/// # Errors
///
/// Returns a [`Problem`] where the stack cannot be read, where the service named is
/// not one it declares, where the engine will not say what it has pulled, and for
/// any reason the confirmed run refuses to proceed.
pub(crate) async fn update(ctx: &Ctx, asked: Asked) -> Result<Report, Box<Problem>> {
    // The pins come from the manifest, which is validated as it is read — so a stack
    // declaring a tag that moves under it is refused here rather than being updated
    // to whatever that tag pointed at today.
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    let moving = narrowed(&manifest, asked.service.as_deref())?;

    let images = ctx
        .seams
        .images
        .images()
        .await
        .map_err(|_| Box::new(not_checked()))?;
    let changes = update::changes(&moving, &images, &ctx.settings.project);
    let changes = moving::apart(ctx, changes);
    let moving_in = moving::read(ctx, &manifest, asked.service.as_deref()).await;
    let stops = staging::stops(ctx, &manifest, &changes, moving::would_update(&moving_in));
    let interrupts = stopping::now(ctx, stops, &moving_in).await;
    let offer = offering::offered(&changes, &moving::words(&moving_in), &interrupts);
    if let Some(answered) = asked.offer.as_deref().filter(|answered| *answered != offer) {
        let since = offering::since(
            answered,
            &offer,
            &interrupts,
            &offering::known(ctx, &manifest),
        );
        return Err(Box::new(offering::moved(answered, &offer, &since)));
    }
    moving::unstray(&moving_in, &asked.approved)?;

    let installed = crate::app::plugins::read_or_empty(ctx).installed().to_vec();
    let before = if asked.confirm {
        resting::running(ctx).await
    } else {
        None
    };
    let guards = if asked.confirm {
        crate::app::plugins::guarding::taken(ctx, &manifest).await
    } else {
        crate::app::plugins::guarding::rehearsed(ctx, &manifest).await
    };
    let report = if asked.confirm {
        let bringing = moving::updates(&moving_in, &asked.approved);
        let applied = Box::pin(staging::apply(
            ctx,
            &manifest,
            (changes, bringing),
            asked.underway,
        ))
        .await;
        if applied.is_err() {
            crate::seed::run::moved_aloud(ctx, &guards).await;
        }
        applied?
    } else {
        Report::proposed(changes, waiting(ctx, stops).await, false)
    };
    let moved = if asked.confirm && !ctx.dry_run && left_whole(&report) {
        Box::pin(moving::taken(ctx, &moving_in, &asked.approved)).await
    } else {
        Vec::new()
    };
    let ports = Box::pin(crate::seed::run::republished_since(ctx, &installed)).await;
    let mut unsettled = crate::seed::run::left(Vec::new(), guards.iter().chain(&moved));
    unsettled.extend(ports);
    let left_stopped = if ctx.dry_run || report.halted.is_some() {
        Vec::new()
    } else {
        resting::stopped_again(ctx, &manifest, before).await
    };
    let (interrupts, backs_up) = if asked.confirm && !ctx.dry_run {
        let stopped = stopping::ran(report.interrupts, &interrupts, &moved);
        (stopped, report.backup.is_some())
    } else {
        (interrupts, stops)
    };
    let on_offer = moving::stated(
        crate::app::plugins::moving_in::on_offer(ctx, &manifest).await,
        &moving_in,
    );
    Ok(Report {
        state: stands(report.state, &moved, !on_offer.is_empty()),
        offer,
        proxy: stopping::proxy(ctx, &interrupts),
        interrupts,
        backs_up,
        left_stopped,
        unvetted: crate::overlay::unvetted(ctx),
        moves: on_offer,
        moved,
        guards,
        unsettled,
        ..report
    })
}

/// The one word a run comes to over the stack's own `services` and what is installed beside
/// them: each plugin it `moved` or could not, and whether one is still `on_offer`.
fn stands(services: Standing, moved: &[Moved], on_offer: bool) -> Standing {
    let took = moved.iter().any(|one| one.taken);
    let left = moved.iter().any(|one| !one.taken);
    match services {
        Standing::Current if took && left => Standing::Partial,
        Standing::Current if took => Standing::Updated,
        Standing::Current if left => Standing::Failed,
        Standing::Current if on_offer => Standing::UpdatesAvailable,
        Standing::Updated if left => Standing::Partial,
        services => services,
    }
}

/// Whether a run left the stack as it means to: nothing halted it, it could say what it
/// first started, every part it first started is claimed, and nothing it first started was
/// stopped again for a proof that did not hold. Only such a run takes the moves in place
/// on offer.
fn left_whole(report: &Report) -> bool {
    report.halted.is_none()
        && report.first.unasked.is_none()
        && report.first.unclaimed.is_empty()
        && report.first.stopped.is_empty()
        && report.first.unstopped.is_empty()
}

/// The services this run is about: the one named, or every one the stack declares.
///
/// A name the stack does not declare is refused rather than quietly matching
/// nothing, which would read as a stack already up to date.
fn narrowed(manifest: &Manifest, service: Option<&str>) -> Result<Vec<Ours>, Box<Problem>> {
    let every = pins(manifest);
    let Some(named) = service else {
        return Ok(every);
    };
    let only: Vec<Ours> = every
        .into_iter()
        .filter(|pin| pin.service == named)
        .collect();
    if only.is_empty() {
        return Err(Box::new(no_such_service(named, manifest)));
    }
    Ok(only)
}

/// The update that waits for the downloads.
const WAIT: &str = "lemonfiber update stack --confirm --wait";

/// The update that interrupts them.
const INTERRUPT: &str = "lemonfiber update stack --confirm --interrupt";

/// What the download clients are working on, where a run is `stopping` them.
///
/// Asked only when there is a step to take. A stack already on every pin has nothing
/// to warn anybody about, and going to two clients to establish that would be this
/// command making work out of an answer of "nothing".
async fn waiting(ctx: &Ctx, stopping: bool) -> InFlightReport {
    if !stopping {
        return InFlightReport::default();
    }
    in_flight(ctx, &[], &[]).await
}

/// What is in flight, as an operator would read it.
fn named(active: &[Unfinished]) -> Vec<String> {
    active
        .iter()
        .map(|one| format!("{} ({}%)", one.name, one.progress))
        .collect()
}

/// The refusal for an engine that will not say what it has pulled.
fn not_checked() -> Problem {
    Problem::new(
        NOT_CHECKED,
        "What is running could not be read, so no update was worked out",
        "Which version each service stands on is the engine's answer, and it did not give one. \
         Nothing was pulled, started or stopped.",
        Remedy::new("Start the container engine, then ask again"),
    )
    .in_state(State::Guided)
}

/// The refusal for a service the stack does not declare.
fn no_such_service(named: &str, manifest: &Manifest) -> Problem {
    let declared: Vec<&str> = manifest
        .services
        .iter()
        .map(|service| service.id.as_str())
        .collect();
    Problem::new(
        NO_SUCH_SERVICE,
        format!("{named} is not a service this stack declares"),
        "An update narrowed to one service has to name one, and a name that matches nothing \
         would read as a stack already up to date.",
        Remedy::new("Name one of the services the stack declares").with_detail(declared.join(", ")),
    )
    .in_state(State::Guided)
}

/// The refusal for a backup that was not made, once everything stopped for it runs again.
///
/// What stopped the backup is carried as the cause: the backup's own words are about the
/// archive, and nothing in them says that the stack was stopped for it and runs again.
fn nothing_updated(cause: Problem) -> Problem {
    Problem::declared(
        BACKUP_NOT_MADE,
        "the backup could not be made, so nothing was updated and everything runs as before",
    )
    .caused_by(cause)
}

/// The refusal for a backup that was not made, where each of `down`, stopped for it, could
/// not be started again.
fn left_down(down: &[String], cause: Problem) -> Problem {
    Problem::new(
        CAPTURE_LEFT_IT_DOWN,
        format!(
            "the backup could not be made, and these were stopped for it and did not start \
             again: {}",
            down.join(", ")
        ),
        "Nothing was updated and nothing opened its state on a newer image, so there is \
         nothing to undo.",
        Remedy::new("Start them again").with_detail("lemonfiber up"),
    )
    .or_try(Remedy::new(
        "Then fix what stopped the backup and ask for the update again",
    ))
    .caused_by(cause)
}

/// The refusal for a run that would interrupt what is still coming down and was not told
/// what to do about it.
///
/// Refused rather than reported and carried out. The wait is the offer, and an
/// offer nothing stops the run from walking past is not one — a torrent at ninety-four
/// per cent does not resume where it left off on every tracker, and the operator who
/// would mind is the one who cannot see this list from the command they typed.
fn still_transferring(read: &InFlightReport) -> Problem {
    let count = read.downloads.len();
    let silent = untold(&read.unread);
    let said = match (count, &silent) {
        (0, Some(silent)) => silent.trim_end_matches('.').to_owned(),
        _ => format!("{count} download{} still coming down", s(count)),
    };
    let mut detail = named(&read.downloads);
    detail.extend(silent.filter(|_| count > 0));
    let refused = Problem::new(
        STILL_TRANSFERRING,
        said,
        "Updating stops the download clients, and what is part-way down does not always resume \
         where it left off. Nothing has been pulled, stopped or changed.",
        Remedy::new("Let them finish first, then update").with_detail(WAIT),
    )
    .or_try(Remedy::new("Or interrupt them and update now").with_detail(INTERRUPT))
    .in_state(State::Guided);
    if detail.is_empty() {
        refused
    } else {
        refused.with_detail(detail.join("\n"))
    }
}

#[cfg(test)]
mod tests;
