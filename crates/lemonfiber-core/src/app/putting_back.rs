//! Putting back one run of changes, named by the stamp the history shows.
//!
//! Between `doctor --undo`, which reverses the last repair and nothing else, and
//! `rewind`, which unwinds the whole journal, sat the thing an operator actually asks
//! for: *that* seed, *that* reconfigure — the one they can see in the history and now
//! regret. This is that middle, and it is the same executor underneath: the changes that
//! live inside a service go back through that service, and what is left goes back on the
//! host.
//!
//! A run, never a change on its own. The operation and the stamp together are the unit
//! an operator agreed to, and undoing half of one leaves a machine in a state nobody
//! chose — so naming any change of a run names the run, which is what the history's
//! "alongside" count tells them before they ask.
//!
//! Nothing is put back until every change of the run has been judged. A reversal that
//! carried out three of five and then met one it could not is a machine in a state
//! nobody has been told about, and the judgement is already available without touching
//! anything.

use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::journal::{Change, Undo};
use crate::rollback::{standing, together, Reversal as Judgement};

use super::repair::told;
use super::Ctx;

// What a reversal that cannot go ahead says, and why.
mod refused;
use refused::{cannot_succeed, more_than_one, no_such_run, nowhere_to_look};
#[cfg(test)]
mod tests;

mod recorded;
use recorded::recording;
mod running;

/// What putting a run back came to.
///
/// A report rather than a bare list, because it is what an envelope carries and an
/// envelope carries a document. Two lists, and the second is the one that matters when
/// it is not empty: what went back, and what did not with the reason it did not.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "UndoReversal")]
pub struct Reversal {
    /// What was put back, in the order it was — or, on a run that only said what it
    /// would do, what would go back.
    pub reversed: Vec<Undo>,
    /// What was not put back, each with the reason it was not.
    ///
    /// A reversal an operator asked for by name has to say what it did *not* do. Five
    /// changes asked back and three carried out is a machine in a state nobody has been
    /// told about, and "some of it worked" is the sentence that makes somebody go
    /// looking by hand. Empty where everything went back, which is the common case.
    ///
    /// On a run that only said what it would do, this is what it cannot promise: a
    /// change that goes back through the service that made it goes back only where that
    /// service is answering, and a rehearsal has not asked one.
    pub left: Vec<Left>,
    /// What putting these changes back means beyond the changes themselves.
    ///
    /// Empty on almost every run. What lands here is a change the judgement can put
    /// back in full and that still leaves something behind — the one in force today
    /// being a setting that re-points where data lives, which goes back while the
    /// library stays exactly where it was moved to.
    ///
    /// Neither list above can carry it. It did not fail to go back, so it is not what
    /// was left; and reporting only that it went back would send an operator looking
    /// for their files at an address that no longer names them.
    #[serde(default)]
    pub noted: Vec<Noted>,
    /// Whether this run only said what it would put back.
    ///
    /// A flag rather than a second shape, because the two lists mean the same thing
    /// either way and a caller reading them should read one document. What changes is
    /// the tense a surface says them in.
    pub rehearsed: bool,
    /// Every grant to a third-party plugin putting these changes back ended, or would end;
    /// each says the plugin may still hold the credential.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ended: Vec<crate::credential::Ended>,
    /// Every grant to a third-party plugin putting these changes back gave again, or would
    /// give again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub given: Vec<crate::credential::Granted>,
}

impl Reversal {
    /// This reversal, with every grant what it put back ended or gave again said in the
    /// shape every other grant is said in.
    #[must_use]
    pub(crate) fn crossing(self) -> Self {
        let regranted = |give: bool| {
            self.reversed
                .iter()
                .filter_map(move |undo| match &undo.action {
                    crate::journal::Action::Regrant {
                        plugin,
                        grant,
                        give: given,
                    } if *given == give => Some((plugin.as_str(), grant)),
                    _ => None,
                })
        };
        let ended = regranted(false)
            .map(|(plugin, grant)| crate::credential::Ended::of(plugin, grant))
            .collect();
        let given = regranted(true)
            .map(|(plugin, grant)| crate::credential::Granted::of(plugin, grant))
            .collect();
        Self {
            ended,
            given,
            ..self
        }
    }
}

/// One change a reversal did not put back, and why it did not.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "UndoLeft")]
pub struct Left {
    /// What the change was against — a service, or lemonfiber's own environment file.
    pub target: String,
    /// Why it is still standing, in the operator's terms.
    pub because: String,
}

/// What putting one change back means beyond the change itself.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "UndoNoted")]
pub struct Noted {
    /// What the change was against.
    pub target: String,
    /// What goes back, what does not go with it, and what to do instead.
    pub because: String,
}

/// Every refusal of putting a change back that a request is answered with for what it
/// asked: a guard moved onto its plugin for good, whether by an undo or a removal.
pub const REFUSALS: [crate::error::Code; 1] = [crate::error::codes::undo::MOVED_FOR_GOOD];

/// The operation a reversal records its own work under, so it can be put back in turn.
pub const OPERATION: &str = "undo";

/// Why a rehearsal will not promise a change that lives inside a service.
const NEEDS_THE_SERVICE: &str = "it goes back through the service that made it, so it \
     goes back only where that service is answering when this is run for real";

/// Put back the last repair, or the run a stamp names.
///
/// # Errors
///
/// Returns a [`Problem`] where the run cannot be found, where the stamp names more than
/// one, where the judgement says the run cannot be put back, or for any reason the
/// executor underneath gives.
pub async fn undo(ctx: &Ctx, run: Option<Instant>) -> Result<Reversal, Box<Problem>> {
    match run {
        None => super::repair::reversing(ctx).await,
        Some(at) => named(ctx, at).await,
    }
}

/// Where the journal and the project are, or the refusal of a machine with neither.
fn laid_out(ctx: &Ctx) -> Result<(crate::config::paths::Paths, std::path::PathBuf), Box<Problem>> {
    super::targets::layout(ctx)
        .zip(super::project::directory(ctx))
        .ok_or_else(|| Box::new(nowhere_to_look()))
}

/// Put back the run stamped `at`.
async fn named(ctx: &Ctx, at: Instant) -> Result<Reversal, Box<Problem>> {
    let (paths, stack) = laid_out(ctx)?;
    let journal = super::recover::journal_at(&paths.journal())
        .map_err(|failure| Box::new(failure.problem()))?;
    let changes = journal.changes();

    let operation = moved_at(changes, at).map_or_else(|| operation_at(changes, at), Ok)?;
    let run: Vec<&Change> = together(changes, &operation, at);
    carried_out(
        ctx,
        (&paths, &stack),
        changes,
        &run,
        (&at.to_string(), None),
    )
    .await
}

/// The run stamped `at` that moved a guard onto its plugin, where one did: judged as that
/// run whatever else shares its stamp, so it is refused for good rather than as one of
/// several.
fn moved_at(changes: &[Change], at: Instant) -> Option<String> {
    changes
        .iter()
        .find(|change| {
            change.at == at && matches!(change.kind, crate::journal::Kind::MovedInPlace { .. })
        })
        .map(|change| change.operation.clone())
}

/// Put back every change `whose` claims, called `at` in what is said about it.
///
/// The same machinery as an undo of a stamp and deliberately not a second one: what
/// differs between taking a plugin off a machine and putting back a run somebody named
/// is which changes are gathered, and nothing else. The judgement, the order, the
/// execution, the record of having done it and the account given are one path — so a
/// removal inherits the rollback layer's refusals rather than being written to agree
/// with them.
///
/// # Errors
///
/// Where there is nowhere to look for the record, where the judgement says a change
/// cannot be put back — drift, or a later change that depends on it — or for any reason
/// the executor underneath gives.
pub(crate) async fn everything(
    ctx: &Ctx,
    at: &str,
    whose: &(dyn Fn(&Change) -> bool + Sync),
) -> Result<Reversal, Box<Problem>> {
    let (paths, stack) = laid_out(ctx)?;
    let journal = super::recover::journal_at(&paths.journal())
        .map_err(|failure| Box::new(failure.problem()))?;
    let changes = journal.changes();

    let run = crate::rollback::everything(changes, whose);
    let leaving = crate::plugin::owned_by(at);
    carried_out(ctx, (&paths, &stack), changes, &run, (at, leaving)).await
}

/// Whether [`everything`] would go ahead, asked without touching anything.
///
/// For a caller with something of its own to do before the reversal — a plugin's
/// containers come off before its files go back — and which must not do it if the
/// reversal is then going to refuse. Asked of the same judgement [`everything`] makes,
/// so the answer here and the refusal there cannot disagree.
///
/// # Errors
///
/// The ones [`everything`] would give before touching anything: nowhere to look for
/// the record, or a change the judgement will not put back.
pub(crate) fn admitted(
    ctx: &Ctx,
    at: &str,
    whose: &dyn Fn(&Change) -> bool,
) -> Result<(), Box<Problem>> {
    let paths = super::targets::layout(ctx).ok_or_else(|| Box::new(nowhere_to_look()))?;
    let journal = super::recover::journal_at(&paths.journal())
        .map_err(|failure| Box::new(failure.problem()))?;
    let changes = journal.changes();
    judged(
        ctx,
        changes,
        &crate::rollback::everything(changes, whose),
        at,
    )
    .map(drop)
}

/// Judge a set of changes whole, then put them back newest first.
///
/// `at` is what a refusal calls the thing being put back: the stamp where an operator
/// asked for a run, and the plugin where one is being removed. It is read into the
/// sentence and never looked up by, which is what lets one path serve both. `leaving` is
/// the plugin being removed, none of whose files is written again.
async fn carried_out(
    ctx: &Ctx,
    (paths, stack): (&crate::config::paths::Paths, &std::path::Path),
    changes: &[Change],
    run: &[&Change],
    (at, leaving): (&str, Option<&str>),
) -> Result<Reversal, Box<Problem>> {
    let noted = judged(ctx, changes, run, at)?;

    // Newest first, which is the order a reversal has to take and the order the
    // repair's own reversal already takes. A run that made a directory and then made
    // one inside it is put back by removing the inner one first; walking the record
    // forwards would meet the outer directory while its child is still in it, and a
    // directory that will not empty stops the whole reversal.
    let undos: Vec<Undo> = run
        .iter()
        .rev()
        .filter(|change| !change.wrote_nothing())
        .map(|change| change.undo())
        .collect();

    // A rehearsal stops here, and here is where a real run stops being reversible: the
    // judgement above is the whole of what can be known without touching anything, and
    // everything below it reaches a service, rewrites the environment file or records
    // what it did. What it reports is that judgement — every change of the run, split by
    // whether putting it back needs something to be answering.
    if ctx.dry_run {
        return Ok(Reversal {
            noted,
            ..would_reverse(undos)
        });
    }

    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    let reached = super::recover::reconfigured(ctx, &undos, &manifest).await;
    // A key goes back through the keys themselves, where the clock and the narrator a
    // revoke is heard through are; everything else on this machine goes back on disk.
    let (running, left) = running::parted(&reached.left);
    let (revoking, left): (Vec<Undo>, Vec<Undo>) = left.into_iter().partition(|undo| {
        crate::keys::run::revoked_by(undo).is_some()
            || crate::device_keys::run::revoked_by(undo).is_some()
    });
    for name in revoking.iter().filter_map(crate::keys::run::revoked_by) {
        crate::keys::run::undone(ctx, name).await?;
    }
    for name in revoking
        .iter()
        .filter_map(crate::device_keys::run::revoked_by)
    {
        crate::device_keys::run::undone(ctx, name).await?;
    }
    let carried = super::recover::carrying_out(
        ctx.seams.confined.as_ref(),
        &left,
        &paths.env_file(),
        Vec::new(),
    )?;
    super::recover::reheld(ctx, &carried, leaving)?;
    let (ran, unran) = running::ran(ctx, stack, &running).await;

    // The account rather than the instruction, which is the division `told` exists to
    // make: what a reversal is carried out *with* holds the values it puts back, and
    // what it reports must not. Applied here as well as on the path that puts back the
    // last repair — both fill in the same `Outcome::Undo`, a terminal prints it and
    // `/api/undo` serves it, and a rule that holds on one of the two roads to it is a
    // rule that holds half the time.
    let reversed: Vec<Undo> = reached
        .put_back
        .iter()
        .chain(revoking.iter())
        .chain(carried.done.iter())
        .chain(ran.iter())
        .cloned()
        .map(told)
        .collect();

    // Recorded before the report is built, so a reversal that is reported is a reversal
    // that is in the record. The changes it writes are the inverse of the ones it put
    // back, which is what makes this run answerable to the same command.
    super::recover::journalled(&paths.journal(), &recording(run, &reversed, ctx.stamp()))
        .map_err(|failure| Box::new(super::recover::unrecorded("The reversal", &failure)))?;

    let mut left = standing_after(&reached.unreached, &carried);
    left.extend(unran);
    Ok(Reversal {
        reversed,
        left,
        noted,
        rehearsed: false,
        ..Reversal::default()
    }
    .crossing())
}

/// What a run of changes would come to, with none of it coming to that.
///
/// The split is read off each change rather than found out by trying it: a change that
/// lives inside a service goes back through that service and everything else goes back
/// on this machine, which is the division `recover::reconfigured` makes when it carries
/// them out. Finding out the other way would mean a rehearsal opening a client
/// and setting a field in order to discover that it could — which is the write, done to
/// describe itself.
#[must_use]
pub(crate) fn would_reverse(undos: Vec<Undo>) -> Reversal {
    let (through_a_service, here): (Vec<Undo>, Vec<Undo>) = undos
        .into_iter()
        .partition(|undo| matches!(undo.action, crate::journal::Action::Reconfigure { .. }));
    Reversal {
        // Withheld the way a reversal that happened withholds. A rehearsal names the
        // same changes and so would carry the same values out of the journal, and a
        // credential is not less exposed for having been reported about a write nobody
        // made.
        reversed: here.into_iter().map(told).collect(),
        left: through_a_service
            .into_iter()
            .map(|undo| Left {
                target: undo.target,
                because: NEEDS_THE_SERVICE.to_owned(),
            })
            .collect(),
        // Filled in by whoever judged the changes, where anything was judged at all.
        // This function is handed undos rather than changes, and a note is a fact about
        // the change it came from.
        noted: Vec::new(),
        rehearsed: true,
        ..Reversal::default()
    }
    .crossing()
}

/// The one operation a stamp names, refusing where it names none or several.
fn operation_at(changes: &[Change], at: Instant) -> Result<String, Box<Problem>> {
    let mut named: Vec<&str> = changes
        .iter()
        .filter(|change| change.at == at)
        .map(|change| change.operation.as_str())
        .collect();
    named.sort_unstable();
    named.dedup();
    match named.as_slice() {
        [] => Err(Box::new(no_such_run(&at.to_string()))),
        [one] => Ok((*one).to_owned()),
        several => Err(Box::new(more_than_one(&at.to_string(), several))),
    }
}

/// The judgement, made whole before anything is touched.
///
/// Answers with what going back *also* means for the changes it will put back, and
/// refuses at the first change it will not: drift, or a later change that depends on
/// it. One function for [`carried_out`] and [`admitted`], so the question asked before
/// a caller's own first step and the one asked before the reversal's are the same one.
///
/// # Errors
///
/// Where a change of the run cannot be put back.
fn judged(
    ctx: &Ctx,
    changes: &[Change],
    run: &[&Change],
    at: &str,
) -> Result<Vec<Noted>, Box<Problem>> {
    // Read once rather than per change: the drift question asks the same file as many
    // times as there are entries otherwise.
    let holds = crate::settings::holding(ctx);

    // What a file holds, for a region: whether it is still the one that was written.
    let reads = |path: &str| -> Option<String> { std::fs::read_to_string(path).ok() };

    // Judged whole before anything is touched. The refusal carries the reason the
    // judgement gave and what to do instead, which for a change nothing here can put
    // back is the only useful half of the answer.
    let mut noted: Vec<Noted> = Vec::new();
    for change in run {
        let position = changes
            .iter()
            .position(|held| held == *change)
            .unwrap_or(changes.len());
        let later = changes.get(position + 1..).unwrap_or_default();
        let verdict = standing(change, later, &holds, &reads);
        if verdict.reversal == Judgement::None {
            // The reason and what to do instead, joined rather than branched on: a
            // refusal carrying no remedy is a shape this judgement does not produce, and
            // a branch for it would be a line no test could ever reach.
            if let Some((code, refusal)) = verdict
                .refusal
                .as_ref()
                .and_then(|refusal| refusal.code.map(|code| (code, refusal)))
            {
                return Err(Box::new(refused::of_its_own(
                    code,
                    at,
                    &change.target,
                    refusal,
                )));
            }
            let why = verdict
                .refusal
                .map(|refusal| {
                    [Some(refusal.because), refusal.instead]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<String>>()
                        .join(" — ")
                })
                .unwrap_or_default();
            return Err(Box::new(cannot_succeed(at, &change.target, &why)));
        }
        // It goes back, and going back is not the whole of what happens. A judgement
        // that says so on a change it can still carry out is saying the one thing an
        // operator would otherwise find out by going to look.
        // Read off the refusal rather than branched on: a partial judgement always says
        // what it leaves, and a branch for one that did not would be a line no test reaches.
        if verdict.reversal == Judgement::Partial {
            noted.extend(verdict.refusal.map(|refusal| {
                Noted {
                    target: change.target.clone(),
                    because: [Some(refusal.because), refusal.instead]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<String>>()
                        .join(" — "),
                }
            }));
        }
    }
    Ok(noted)
}

/// What a reversal left standing, as the report says it.
///
/// Six lists and five reasons, walked as one: a change only a service can undo where
/// that service did not answer, a setting somebody has chosen since, a sealed record that
/// would not open, a directory still holding something this run did not put there, and a
/// secret whose earlier value was not kept. The second and third cannot arise on this
/// path for an environment setting — the judgement above refuses a run holding either
/// before anything is touched — but they are carried rather than dropped, because the
/// executor can still meet one and a report that silently lost it would be the thing this
/// field exists to prevent.
///
/// A directory still holding something is what a plugin removal meets in the ordinary
/// course of things: two plugins keep their documents in one directory, the first of
/// them made it, and the first to leave finds the second's still inside.
fn standing_after(unreached: &[String], carried: &super::recover::Carried) -> Vec<Left> {
    [
        (unreached, "the service that made it did not answer"),
        (
            carried.beyond_reach.as_slice(),
            "the service that made it did not answer",
        ),
        (
            carried.theirs.as_slice(),
            "it holds something chosen since, which putting this back would discard",
        ),
        (
            carried.unread.as_slice(),
            "the record of what it held is sealed under a key this machine no longer has",
        ),
        (
            carried.still_holding.as_slice(),
            "it still holds something this run did not put there",
        ),
        (
            carried.to_replace.as_slice(),
            "it is a secret that must be replaced at the terminal: it holds something other \
             than the change left, or its earlier value is not kept",
        ),
    ]
    .into_iter()
    .flat_map(|(targets, because)| {
        targets.iter().map(move |target| Left {
            target: target.clone(),
            because: because.to_owned(),
        })
    })
    .collect()
}
