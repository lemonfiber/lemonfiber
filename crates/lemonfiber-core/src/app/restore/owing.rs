//! What a restore owes the services it put back, and the start that settles it.
//!
//! A restore needs the stack stopped and leaves it so, while wiring the services again and
//! trying their credentials need them running. What is owed is written down service by service
//! when the restore lands, and each start settles it for what runs then. Nothing counts as
//! settled because something else was.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::household;
use crate::app::{record, Ctx};
use crate::backup::Grounds;
use crate::config::paths::Paths;
use crate::docker::{survey_beside, Service, State};
use crate::doctor::{Category, Finding, Narrowing, Verdict};
use crate::error::Problem;
use crate::model::{AfterRestore, CredentialState, OwedAfterRestore, RestoredCredential, Unmade};
use crate::seed::{Report, State as Wired, Wiring};

/// What the last restore owes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Debt {
    /// Each service whose connections with the others are still to be made again.
    unwired: BTreeSet<String>,
    /// Each service whose credentials are still to be checked.
    unchecked: BTreeSet<String>,
    /// Whether the credentials of what is outside the stack are still to be checked.
    outside: bool,
}

/// What the credentials of what is outside the stack are called.
const OUTSIDE: &str = "Your indexer";

/// Why nothing could be done while the engine is silent.
const SILENT: &str = "Docker did not say what runs, so nothing was connected or checked";

/// Why nothing is done while somebody who left may be in the household's accounts still.
const KEPT_SHUT: &str = "whoever left the household since the backup is not kept out of the \
                         restored accounts yet, so nothing was connected or checked";

/// Why the credentials of a service that does not run are not known.
const DOWN: &str = "it does not run, so nothing could be asked";

/// Write down what a restore that landed at `ctx` owes each service it left with files of its
/// own, wherever they came from: each of them may hold a key of one it put back.
///
/// # Errors
///
/// Returns the refusal where it could not be written, so it would be owed with nothing to say so.
pub(super) fn incurred(ctx: &Ctx, paths: &Paths) -> Result<(), Box<Problem>> {
    let grounds = Grounds::of(ctx, paths);
    let services: BTreeSet<String> = grounds
        .standing()
        .into_iter()
        .filter(|name| {
            [grounds.service(name), grounds.mounted(name)]
                .iter()
                .any(|at| holds_something(at))
        })
        .collect();
    let debt = Debt {
        unwired: services.clone(),
        unchecked: services,
        outside: true,
    };
    let _ = std::fs::remove_file(paths.restored());
    record::keep(Some(&paths.restored()), &debt)
}

/// Whether the directory at `at` holds anything, or cannot be looked in.
fn holds_something(at: &Path) -> bool {
    match std::fs::read_dir(at) {
        Ok(mut entries) => entries.next().is_some(),
        Err(why) => why.kind() != std::io::ErrorKind::NotFound,
    }
}

/// What the last restore still owes each service that can be started here, and what is outside
/// the stack; nothing where that cannot be read, which [`unread`] says.
pub(crate) fn standing(ctx: &Ctx) -> Vec<OwedAfterRestore> {
    let debt = loaded(ctx).unwrap_or_default();
    listed(&debt, &startable(ctx))
}

/// Why what the last restore owes cannot be read, where it cannot.
pub(crate) fn unread(ctx: &Ctx) -> Option<Box<Problem>> {
    loaded(ctx).err()
}

/// What a rehearsed start says is owed, or nothing where nothing is.
pub(crate) fn rehearsed(ctx: &Ctx) -> Option<AfterRestore> {
    let owed = standing(ctx);
    let after = (!owed.is_empty()).then(|| AfterRestore {
        owed,
        ..AfterRestore::default()
    });
    AfterRestore::telling(after, household::rehearsed(ctx))
}

/// Settle what the last restore owes for what runs now, and say what that came to; nothing where
/// nothing is owed. The services are wired again first, and their credentials are tried on what
/// that left. Neither one failing fails the start it is part of.
pub(crate) async fn settled(ctx: &Ctx) -> Option<AfterRestore> {
    let debt = match loaded(ctx) {
        Ok(debt) if debt == Debt::default() => return None,
        Ok(debt) => debt,
        Err(why) => {
            return Some(AfterRestore {
                undone: vec![why.summary.clone()],
                ..AfterRestore::default()
            })
        }
    };
    let startable = startable(ctx);
    if listed(&debt, &startable).is_empty() {
        written(ctx, &Debt::default());
        return None;
    }
    let mut after = AfterRestore::default();
    match running(ctx).await {
        _ if household::stands(ctx) => after.undone.push(KEPT_SHUT.to_owned()),
        Some(up) => {
            if !debt.unwired.is_disjoint(&up) {
                rewired(ctx, &mut after).await;
            }
            if debt.outside || !debt.unchecked.is_disjoint(&up) {
                rechecked(ctx, &up, &mut after).await;
            }
        }
        None => after.undone.push(SILENT.to_owned()),
    }
    after.owed = standing(ctx);
    Some(after)
}

/// Take what wiring the services as `report` says settled off what is owed: each service that
/// ran, but for one it could not connect to another that ran.
pub(crate) async fn wired(ctx: &Ctx, report: &Report) {
    let Some(mut debt) = loaded(ctx).ok().filter(|debt| !debt.unwired.is_empty()) else {
        return;
    };
    let Some(up) = running(ctx).await.filter(|_| !report.rehearsed) else {
        return;
    };
    let names = startable(ctx);
    let left = left_by(&report.wirings, &names, &up);
    debt.unwired
        .retain(|service| !up.contains(service) || left.contains(service));
    written(ctx, &debt);
}

/// Wire the services again, and say in `after` what that came to.
async fn rewired(ctx: &Ctx, after: &mut AfterRestore) {
    match Box::pin(crate::seed::run::seeded(ctx, false)).await {
        Ok(report) => told(report, after),
        Err(why) => after.undone.push(format!(
            "the connections between the services could not be made again: {}",
            why.summary
        )),
    }
}

/// Say in `after` what `report` made and what it could not.
fn told(report: Report, after: &mut AfterRestore) {
    for one in report.wirings {
        let connection = one.connection;
        match one.state {
            Wired::Wired | Wired::Restarted { .. } | Wired::TakenBack => {
                after.reconciled.push(connection);
            }
            Wired::Skipped { reason: why }
            | Wired::Failed { detail: why }
            | Wired::Refused { reason: why } => after.unmade.push(Unmade { connection, why }),
            _ => {}
        }
    }
}

/// Try the credentials of each service that is owed it, `up` being those that run, and of what is
/// outside the stack, say in `after` what each came to, and take off what is owed each one that
/// answered.
async fn rechecked(ctx: &Ctx, up: &BTreeSet<String>, after: &mut AfterRestore) {
    let findings = match checked(ctx).await {
        Ok(findings) => findings,
        Err(why) => {
            after.undone.push(format!(
                "the credentials could not be checked: {}",
                why.summary
            ));
            return;
        }
    };
    let mut debt = loaded(ctx).unwrap_or_default();
    let owed = |finding: &&Finding| match &finding.service {
        Some(service) => debt.unchecked.contains(service),
        None => debt.outside && finding.check == crate::doctor::indexer::CHECK,
    };
    let tried: Vec<RestoredCredential> = findings
        .iter()
        .filter(owed)
        .filter_map(|finding| tried(finding, up))
        .collect();
    let unknown: BTreeSet<&str> = tried
        .iter()
        .filter(|one| one.state == CredentialState::NotKnown)
        .filter_map(|one| one.service.as_deref())
        .collect();
    let outside = tried
        .iter()
        .any(|one| one.service.is_none() && one.state == CredentialState::NotKnown);
    debt.unchecked
        .retain(|service| !up.contains(service) || unknown.contains(service.as_str()));
    debt.outside = outside;
    written(ctx, &debt);
    after.credentials = tried;
}

/// What every check of a credential finds now.
///
/// # Errors
///
/// Returns the refusal where the stack or what is installed cannot be read.
async fn checked(ctx: &Ctx) -> Result<Vec<Finding>, Box<Problem>> {
    let (stack, checks) = crate::app::engine::assembled(ctx, false).await?;
    let narrowing = Narrowing::Category(Category::Credentials);
    let report =
        crate::app::engine::examined(ctx, &stack.manifest.services, &checks, &narrowing).await;
    Ok(report.findings)
}

/// What `finding` says of a credential, `up` being the services that run: nothing where it is for
/// something outside the stack that is not set up here.
fn tried(finding: &Finding, up: &BTreeSet<String>) -> Option<RestoredCredential> {
    let is_down = finding
        .service
        .as_ref()
        .is_some_and(|service| !up.contains(service));
    let (state, why) = match &finding.verdict {
        _ if is_down => (CredentialState::NotKnown, Some(DOWN.to_owned())),
        Verdict::Pass { note } => (CredentialState::Valid, note.clone()),
        Verdict::Warn(problem) => (CredentialState::Valid, Some(problem.summary.clone())),
        Verdict::Fail(problem) => (CredentialState::Refused, Some(problem.summary.clone())),
        Verdict::Skipped { .. } if finding.service.is_none() => return None,
        Verdict::Unverified { reason, .. } | Verdict::Skipped { reason } => {
            (CredentialState::NotKnown, Some(reason.clone()))
        }
    };
    Some(RestoredCredential {
        credential: finding.title.clone(),
        service: finding.service.clone(),
        state,
        why,
    })
}

/// Each of `up` a connection among `wirings` leaves to be made: the services one names, where
/// all it names run, or every one where it names none that is known. A connection to a service
/// that does not run is made once that one starts, which is owed of that service itself.
fn left_by(
    wirings: &[Wiring],
    names: &BTreeMap<String, String>,
    up: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut left = BTreeSet::new();
    for one in wirings {
        let is_unanswered =
            matches!(&one.state, Wired::Skipped { reason } if reason == crate::seed::NOT_ANSWERING);
        if !is_unanswered && !matches!(one.state, Wired::Failed { .. }) {
            continue;
        }
        let meant: BTreeSet<&String> = names
            .iter()
            .filter(|(_, name)| is_named(&one.connection, name))
            .map(|(id, _)| id)
            .collect();
        let all_run = names.keys().all(|id| up.contains(id));
        if meant.is_empty() && (!is_unanswered || all_run) {
            left.extend(up.iter().cloned());
        } else if !is_unanswered || meant.iter().all(|id| up.contains(*id)) {
            left.extend(meant.into_iter().cloned());
        }
    }
    left
}

/// Whether `text` holds `name` as words of its own.
fn is_named(text: &str, name: &str) -> bool {
    let ends = |found: Option<char>| found.is_none_or(|one| !one.is_alphanumeric());
    !name.is_empty()
        && text.match_indices(name).any(|(at, _)| {
            let (before, after) = (text.get(..at), text.get(at + name.len()..));
            ends(before.and_then(|text| text.chars().next_back()))
                && ends(after.and_then(|text| text.chars().next()))
        })
}

/// What `debt` comes to for the services of `startable`, by id with the name of each.
fn listed(debt: &Debt, startable: &BTreeMap<String, String>) -> Vec<OwedAfterRestore> {
    let services = startable
        .iter()
        .map(|(id, name)| OwedAfterRestore {
            service: Some(id.clone()),
            name: name.clone(),
            wiring: debt.unwired.contains(id),
            credentials: debt.unchecked.contains(id),
        })
        .filter(|one| one.wiring || one.credentials);
    let outside = debt.outside.then(|| OwedAfterRestore {
        service: None,
        name: OUTSIDE.to_owned(),
        wiring: false,
        credentials: true,
    });
    services.chain(outside).collect()
}

/// Every service a start of everything could bring up here, by id with its name: neither one a
/// plugin replaced, nor one that runs only at the times its schedule names. None where the stack
/// cannot be read.
fn startable(ctx: &Ctx) -> BTreeMap<String, String> {
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return BTreeMap::new();
    };
    let planned = crate::stack::closure::everything(&manifest, ctx.settings.supported())
        .map(|plan| plan.services)
        .unwrap_or_default();
    let replaced = crate::app::targets::replaced_parts(ctx, &manifest);
    let beside = crate::app::plugins::profiled(ctx);
    manifest
        .services
        .iter()
        .filter(|service| service.schedule.is_none() && !service.host_managed)
        .filter(|service| planned.contains(&service.id) && !replaced.contains(&service.id))
        .map(|service| (service.id.clone(), service.name.clone()))
        .chain(beside.into_iter().map(|one| (one.id, one.name)))
        .collect()
}

/// Every service that runs now and is not failing, or nothing where the engine does not say.
async fn running(ctx: &Ctx) -> Option<BTreeSet<String>> {
    let containers = ctx.seams.engine.list(&ctx.settings.project).await.ok()?;
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    let services = survey_beside(
        &manifest,
        &crate::app::plugins::read_beside(ctx, &manifest),
        &manifest.profile_ids::<Vec<String>>(),
        &containers,
        &crate::docker::Halted::default(),
        ctx.settings.supported(),
    );
    Some(
        services
            .into_iter()
            .filter(is_up)
            .map(|one| one.id)
            .collect(),
    )
}

/// Whether `service` runs and does not say it is failing.
fn is_up(service: &Service) -> bool {
    matches!(service.state, State::Running | State::Healthy)
}

/// What is owed, as it is written down.
///
/// # Errors
///
/// Returns the refusal where it is there and cannot be read.
fn loaded(ctx: &Ctx) -> Result<Debt, Box<Problem>> {
    let at = ctx.archives.as_ref().map(|kept| kept.paths.restored());
    record::read(at.as_deref())
}

/// Write down that `debt` is what is owed now; nothing is kept where nothing is.
fn written(ctx: &Ctx, debt: &Debt) {
    let Some(at) = ctx.archives.as_ref().map(|kept| kept.paths.restored()) else {
        return;
    };
    if *debt == Debt::default() {
        let _ = std::fs::remove_file(&at);
    } else {
        let _ = record::keep(Some(&at), debt);
    }
}

#[cfg(test)]
mod tests;
