//! The moves in place a confirmed update takes: each part the bundle installs that the
//! stack still runs as its own service, moved through the plugin install path with the
//! confirmed update as its yes; and each plugin installed at another copy than the one this
//! build pins, updated through the plugin update path the same way.
//!
//! The update's yes answers each move's own offer, and the approvals given beside it
//! answer what each move's install lists apart from that offer: a privileged shape a
//! service would take, a value it would carry somewhere else. A move whose install lists
//! an approval that was not given is not taken, and stays on offer naming each. What the
//! operator approved for the copy installed stands for the copy it is updated to.

use lemonfiber_manifest::Manifest;
use schemars::JsonSchema;
use serde::Serialize;

use crate::app::Ctx;
use crate::app::engine::{self, Claim};
use crate::app::plugins::{Consent, MoveOffered};
use crate::doctor::{Finding, Verdict};
use crate::error::Problem;
use crate::plugin::{Install, Installed, Installs};
use crate::seed::run::Followed;
use crate::update::{Change, Earlier};

/// A move in place this run took, or tried to take and could not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(rename = "StackMoveTaken")]
pub struct Moved {
    /// The plugin the bundle installs.
    pub plugin: String,
    /// The stack's own service it took, or would have taken, the place of.
    pub service: String,
    /// The version it was installed at, where it is updated to this build's copy rather than
    /// moved in place, with what it runs where that copy carries the same number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Whether the plugin now runs in the service's place, at this build's copy.
    pub taken: bool,
    /// Why it was not taken, where it was not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<crate::error::Reason>,
    /// Each step after it that did not come through, carried to the act that took it, whose
    /// answer says what is left of them once it ends.
    #[serde(skip)]
    pub unsettled: Vec<crate::model::Unsettled>,
    /// What is said of each monitor the outside watcher lost to it, or would on a rehearsal,
    /// carried to the act that took it.
    #[serde(skip)]
    pub watched: Option<String>,
}

/// One move on offer, with the name its install's reading goes by or why it could not be
/// read.
#[derive(Debug, Clone)]
pub(crate) struct Read {
    /// The move.
    pub(crate) offered: MoveOffered,
    /// The name of its install's or update's offer, or why there is none.
    pub(crate) agreement: Result<String, String>,
    /// Every service its install has take a privileged shape that was not approved for the
    /// copy installed.
    pub(crate) taking: Vec<crate::plugin::Taking>,
    /// Every approval its install's reading lists that was not given for the copy
    /// installed.
    pub(crate) approvals: Vec<String>,
    /// Every approval that reading lists that was.
    pub(crate) standing: Vec<String>,
    /// Each service an update moves to another version of what it runs.
    pub(crate) changes: Vec<Change>,
    /// Each service of its own that taking it stops.
    pub(crate) interrupts: Vec<String>,
    /// What the outside watcher would lose to it, where it would lose anything.
    pub(crate) watched: Option<String>,
}

/// Every move on offer against `manifest`, narrowed to `service` where one is named, each
/// with its install read.
pub(super) async fn read(ctx: &Ctx, manifest: &Manifest, service: Option<&str>) -> Vec<Read> {
    reading(
        ctx,
        crate::app::plugins::moving_in::on_offer(ctx, manifest)
            .await
            .into_iter()
            .filter(|one| service.is_none_or(|named| named == one.service))
            .collect(),
    )
    .await
}

/// Each of `offered`, with its install read.
pub(crate) async fn reading(ctx: &Ctx, offered: Vec<MoveOffered>) -> Vec<Read> {
    let mut read = Vec::new();
    for offered in offered {
        read.push(read_now(ctx, offered).await);
    }
    read
}

/// `offered` with its install or its update read against what this machine holds now.
async fn read_now(ctx: &Ctx, offered: MoveOffered) -> Read {
    let was = installed(ctx, &offered);
    let before = was
        .as_ref()
        .map_or_else(Vec::new, |one| one.asked(&crate::plugin::taking(one)));
    let updating = offered.from.is_some();
    let read = crate::app::plugins::read_from_this_build(ctx, &offered.plugin, updating).await;
    let installs = read.map_err(|problem| problem.summary.clone());
    let (mut taking, mut asked, mut changes) = (Vec::new(), Vec::new(), Vec::new());
    if let Some(install) = installs.as_ref().ok().and_then(account) {
        taking = crate::plugin::taking(&install.would);
        asked = install.would.asked(&taking);
        changes = was.map_or_else(Vec::new, |was| stepped(ctx, &was, &install.would));
    }
    let (standing, approvals): (Vec<String>, Vec<String>) =
        asked.into_iter().partition(|one| before.contains(one));
    let interrupts = installs
        .as_ref()
        .map_or_else(|_| Vec::new(), |installs| interrupting(&offered, installs));
    taking.retain(|one| !before.contains(&one.approval));
    let watched = installs.as_ref().ok().and_then(|one| one.watched.clone());
    let update = installs.as_ref().ok().and_then(|one| one.update.as_ref());
    let from = update.map(|one| one.from.clone());
    Read {
        offered: MoveOffered {
            from: from.or_else(|| offered.from.clone()),
            ..offered
        },
        agreement: installs.map(|installs| installs.agreement.unwrap_or_default()),
        taking,
        approvals,
        standing,
        changes,
        interrupts,
        watched,
    }
}

/// Each service taking `offered` stops, as `installs`, its reading, accounts for it: what its
/// update says it interrupts, or the stack's own service a move in place takes the place of.
fn interrupting(offered: &MoveOffered, installs: &Installs) -> Vec<String> {
    installs.update.as_ref().map_or_else(
        || vec![offered.service.clone()],
        |update| update.interrupts.clone(),
    )
}

/// The plugin `offered` updates as it is installed; nothing for a move in place, which
/// nothing is installed for yet.
fn installed(ctx: &Ctx, offered: &MoveOffered) -> Option<Installed> {
    offered.from.as_ref()?;
    crate::app::plugins::read_or_empty(ctx)
        .installed()
        .iter()
        .find(|one| one.plugin == offered.plugin)
        .cloned()
}

/// Each service `was` and `would` both hold that the update moves to another version of
/// what it runs, but the adapters, which keep no state of their own, each saying what leads
/// back from it.
pub(crate) fn stepped(ctx: &Ctx, was: &Installed, would: &Installed) -> Vec<Change> {
    let earlier = Earlier::of(
        crate::app::plugins::guarding::guards(&would.plugin),
        crate::plugin::first_party::behind(was).is_some_and(|one| one.withdrawn.is_some()),
        crate::settings::plugin_undo_days(ctx),
    );
    would
        .services
        .iter()
        .filter(|placed| placed.fronts.is_none())
        .filter_map(|placed| {
            let before = was
                .services
                .iter()
                .find(|one| one.service == placed.service)?;
            crate::update::change(&placed.service, &before.tag, &placed.tag)
                .map(|change| change.leaving(earlier))
        })
        .collect()
}

/// `changes` without each service of a plugin installed at another copy than this build's:
/// it runs what that copy pins until the plugin itself is updated.
pub(crate) fn apart(ctx: &Ctx, changes: Vec<Change>) -> Vec<Change> {
    let register = crate::app::plugins::read_or_empty(ctx);
    let behind: Vec<&str> = register
        .installed()
        .iter()
        .filter(|one| crate::plugin::first_party::behind(one).is_some())
        .flat_map(|one| &one.services)
        .map(|placed| placed.service.as_str())
        .collect();
    changes
        .into_iter()
        .filter(|change| !behind.contains(&change.service.as_str()))
        .collect()
}

/// Whether a run given `approved` would update a plugin `read` holds, which is what it
/// makes its backup for where it moves no service.
pub(super) fn updates(read: &[Read], approved: &[String]) -> bool {
    read.iter().any(|one| {
        one.offered.from.is_some() && one.agreement.is_ok() && one.refusal(approved).is_none()
    })
}

/// Whether a run given every approval `read` lists would update a plugin it holds, which
/// stops the stack for its backup.
pub(super) fn would_update(read: &[Read]) -> bool {
    read.iter()
        .any(|one| updates(std::slice::from_ref(one), &one.approvals))
}

impl Read {
    /// Why this is not taken by a run given `approved`: an approval it lists that was not
    /// given, or a service that has been through a later version than the one it would run.
    fn refusal(&self, approved: &[String]) -> Option<String> {
        let missing: Vec<&str> = self
            .approvals
            .iter()
            .filter(|approval| !approved.contains(approval))
            .map(String::as_str)
            .collect();
        if !missing.is_empty() {
            return Some(unapproved(&missing, self.offered.from.is_some()));
        }
        self.changes
            .iter()
            .find(|change| change.refused)
            .map(|change| format!("of {}: {}", change.service, change.because))
    }
}

/// `offered`, each with what its install takes, changes and lists to approve where `read` holds it.
pub(crate) fn stated(offered: Vec<MoveOffered>, read: &[Read]) -> Vec<MoveOffered> {
    offered
        .into_iter()
        .map(|one| {
            match read
                .iter()
                .find(|reading| reading.offered.plugin == one.plugin)
            {
                Some(reading) => MoveOffered {
                    from: reading.offered.from.clone(),
                    taking: reading.taking.clone(),
                    approvals: reading.approvals.clone(),
                    changes: reading.changes.clone(),
                    interrupts: reading.interrupts.clone(),
                    ..one
                },
                None => one,
            }
        })
        .collect()
}

/// Whether every approval `approved` gives is one a move `read` holds lists.
///
/// # Errors
///
/// Where one names nothing any of them lists.
pub(super) fn unstray(
    read: &[Read],
    approved: &[String],
) -> Result<(), Box<crate::error::Problem>> {
    let asked: Vec<(&str, &[String])> = read
        .iter()
        .map(|one| (one.offered.plugin.as_str(), one.approvals.as_slice()))
        .collect();
    crate::app::plugins::none_stray(&asked, approved)
}

/// The words each move adds to the update's offer: the plugin and its install's offer.
pub(super) fn words(read: &[Read]) -> Vec<String> {
    read.iter()
        .flat_map(|one| {
            [
                one.offered.plugin.clone(),
                one.agreement.clone().unwrap_or_default(),
            ]
        })
        .collect()
}

/// What the outside watcher lost to each of `moved`, or on a `reading` would lose to each move
/// `read` holds and to those.
pub(super) fn unwatched<'a>(
    read: &[Read],
    reading: bool,
    moved: impl Iterator<Item = &'a Moved>,
) -> Option<String> {
    let would = read
        .iter()
        .filter(|_| reading)
        .map(|one| one.watched.clone())
        .fold(None, crate::seed::run::joined);
    crate::seed::run::lost(would, moved)
}

/// Take every move `read` holds, each answering its own install's offer and every
/// approval it lists where `approved` gives each, and otherwise left on offer naming
/// those it was not given, and say what the outside watcher lost to each. Each after the
/// first is read again, since what an install or an update names is read off what is
/// installed beside it, one put back included.
pub(crate) async fn taken(
    ctx: &Ctx,
    claim: &Claim,
    read: &[Read],
    approved: &[String],
) -> Vec<Moved> {
    let mut moved: Vec<Moved> = Vec::new();
    for named in read {
        let again = if moved.is_empty() {
            None
        } else {
            Some(read_now(ctx, named.offered.clone()).await)
        };
        let one = again.as_ref().unwrap_or(named);
        let outcome = match (one.agreement.clone(), one.refusal(approved)) {
            (Err(why), _) | (Ok(_), Some(why)) => Err(why),
            (Ok(agreement), None) => Box::pin(brought(
                ctx,
                claim,
                &one.offered,
                Consent {
                    agreement: Some(agreement),
                    approved: [one.approvals.as_slice(), &one.standing].concat(),
                    ..Consent::default()
                },
            ))
            .await
            .and_then(|installs| {
                held(&installs).map(|()| Followed {
                    unsettled: installs.unsettled,
                    watched: installs.watched,
                })
            }),
        };
        let (taken, why) = (outcome.is_ok(), outcome.as_ref().err().cloned());
        let Followed { unsettled, watched } = outcome.unwrap_or_default();
        crate::seed::run::lost_aloud(ctx, watched.as_deref()).await;
        moved.push(Moved {
            plugin: one.offered.plugin.clone(),
            service: one.offered.service.clone(),
            from: one.offered.from.clone(),
            taken,
            why: why.map(Into::into),
            unsettled,
            watched,
        });
    }
    moved
}

/// [`taken`], for an act that does not hold the stack: held for it, with an update that was
/// cut off settled first. Where either cannot be, each move is left on offer, saying why.
pub(crate) async fn taken_alone(ctx: &Ctx, read: &[Read], approved: &[String]) -> Vec<Moved> {
    if read.is_empty() {
        return Vec::new();
    }
    match alone(ctx, read, approved).await {
        Ok(moved) => moved,
        Err(why) => read
            .iter()
            .map(|one| Moved {
                plugin: one.offered.plugin.clone(),
                service: one.offered.service.clone(),
                from: one.offered.from.clone(),
                taken: false,
                why: Some(why.summary.clone().into()),
                unsettled: Vec::new(),
                watched: None,
            })
            .collect(),
    }
}

/// [`taken_alone`], once the stack is held.
///
/// # Errors
///
/// Where the stack cannot be held, or an update that was cut off not be settled.
async fn alone(ctx: &Ctx, read: &[Read], approved: &[String]) -> Result<Vec<Moved>, Box<Problem>> {
    let claim = engine::claimed(ctx, MOVING).await?;
    let moved = async {
        crate::app::plugins::aside::mended_under(ctx, &claim).await?;
        Ok(taken(ctx, &claim, read, approved).await)
    }
    .await;
    engine::released(claim).await;
    moved
}

/// What taking moves is called where it holds the stack.
const MOVING: &str = "plugin update";

/// Why a move whose install, or whose update where `updating`, lists approvals that were
/// not given was not taken.
fn unapproved(missing: &[&str], updating: bool) -> String {
    format!(
        "its {} asks for {}, approved apart from the offer, and it was not given",
        if updating { "update" } else { "install" },
        missing.join(", ")
    )
}

/// Why an install that answered with nothing to record was not taken.
const UNRECORDED: &str = "its install recorded nothing";

/// The one install `installs` accounts for, its own or the one of its update's new version.
fn account(installs: &Installs) -> Option<&Install> {
    let updated = installs.update.as_ref().map(|update| &update.install);
    installs.install.as_deref().or(updated)
}

/// Whether what `installs` accounts for was recorded, or why not: what stopped it, or each
/// of its proofs that did not hold and each check of the stack's it broke, with what that
/// check found.
fn held(installs: &Installs) -> Result<(), String> {
    let install = account(installs).ok_or_else(|| UNRECORDED.to_owned())?;
    if install.recorded {
        return Ok(());
    }
    if let Some(why) = installs
        .update
        .as_ref()
        .and_then(|update| update.stopped.as_ref())
    {
        return Err(format!("its update was put back: {why}{}", down(installs)));
    }
    let unheld: Vec<String> = install
        .proofs
        .iter()
        .filter(|proving| proving.came_to != Some(crate::plugin::Verdict::Passed))
        .map(|proving| proving.proof.clone())
        .chain(
            install
                .verified
                .iter()
                .flat_map(|verified| &verified.broke)
                .map(|broke| found(&broke.now)),
        )
        .collect();
    let what = if installs.update.is_some() {
        "update was put back"
    } else {
        "install was taken back"
    };
    Err(format!(
        "its {what} over {}{}",
        unheld.join(", "),
        down(installs)
    ))
}

/// The check `finding` is of, with what is wrong where it says so.
fn found(finding: &Finding) -> String {
    match &finding.verdict {
        Verdict::Warn(problem) | Verdict::Fail(problem) => {
            format!("{} ({})", finding.check, problem.summary)
        }
        _ => finding.check.clone(),
    }
}

/// What is said where an update that was put back did not leave the copy it replaced
/// running.
fn down(installs: &Installs) -> String {
    installs
        .update
        .as_ref()
        .and_then(|update| update.restored.as_ref())
        .filter(|restored| !(restored.placed && restored.running))
        .map(|restored| format!("; version {} is not running again", restored.version))
        .unwrap_or_default()
}

/// Bring the plugin `offered` names to the tree this build carries, answering `consent`: an
/// update where it is installed at another copy, and an install otherwise.
async fn brought(
    ctx: &Ctx,
    claim: &Claim,
    offered: &MoveOffered,
    consent: Consent,
) -> Result<Installs, String> {
    let plugin = &offered.plugin;
    if offered.from.is_some() {
        crate::app::plugins::updated_from_this_build(ctx, claim, plugin, consent).await
    } else {
        crate::app::plugins::from_this_build(ctx, claim, plugin, consent).await
    }
    .map_err(|problem| refused(&problem))
}

/// Why a move was refused with `problem`, with its cause and what to do about it where that
/// is about files that could not be copied out of a volume first.
fn refused(problem: &crate::error::Problem) -> String {
    use crate::error::codes::{plugin::FILES_NOT_CARRIED, update::BACKUP_NOT_MADE};
    if problem.code == BACKUP_NOT_MADE && problem.cause.is_none() {
        let ways = problem.remedies.iter().map(|way| way.action.clone());
        let mut said = vec![problem.summary.clone(), problem.meaning.clone()];
        said.extend(ways);
        return said.join(". ");
    }
    if problem.code != FILES_NOT_CARRIED {
        return problem.summary.clone();
    }
    let ways = problem.remedies.iter().map(|way| match &way.detail {
        Some(detail) => format!("{} ({detail})", way.action),
        None => way.action.clone(),
    });
    let mut said = vec![problem.summary.clone()];
    said.extend(problem.detail.clone());
    said.push(ways.collect::<Vec<_>>().join("; or: "));
    said.join(". ")
}

#[cfg(test)]
mod tests;
