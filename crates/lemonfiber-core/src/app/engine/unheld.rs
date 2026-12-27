//! What a start is refused over before it changes anything: services running behind a fence
//! on an engine whose containers were not shown to hold the rules a fence installs.
//!
//! The engine is asked only where the answer decides something: where the start would
//! install a part, or where a service it would hold back has a container here. Any other
//! start goes on, holds back what no fence can be written for and names it.

use std::collections::BTreeSet;

use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::error::codes::stack::FENCE_UNHELD;
use crate::error::Problem;
use crate::fence::asking::Unshown;
use crate::plugin::Installed;
use crate::stack::closure::Plan;
use crate::stack::compose::Action;

/// Refuse `action` over `forms`, installing `coming` first, where the engine's containers
/// were not shown to hold a fence's rules and it would install a part or hold back a service
/// that has a container here.
///
/// # Errors
///
/// The refusal, naming each service that needs a fence and why. A stack or forms that do not
/// read, and an engine lemonfiber does not run a stack on, are refused by the start's own
/// pre-flight rather than here.
pub(super) async fn refused(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
    coming: &[Installed],
) -> Result<(), Box<Problem>> {
    if super::remote::usable(ctx).is_err() {
        return Ok(());
    }
    let needing = needing(ctx, forms, action, coming).unwrap_or_default();
    if needing.is_empty() || (coming.is_empty() && !standing(ctx, &needing).await) {
        return Ok(());
    }
    match crate::app::project::fences_shown(ctx, lemonfiber_bundled::FENCE).await {
        Ok(()) => Ok(()),
        Err(why) => Err(Box::new(refusal(&needing, why))),
    }
}

/// What a rehearsal of `action` over `forms` says of the engine it asks nothing: which
/// services a start of it runs behind a fence, and that such a start asks first. Nothing
/// where it runs none.
pub(super) fn rehearsed(ctx: &Ctx, forms: &[String], action: &Action) -> Option<String> {
    let needing = needing(ctx, forms, action, &[]).unwrap_or_default();
    (!needing.is_empty()).then(|| {
        format!(
            "a rehearsal asks the engine nothing; the start asks first whether its containers \
             can hold the firewall rules these services run behind, and changes nothing where \
             they cannot and it would install a part or leave out one already here: {}",
            needing.join(", ")
        )
    })
}

/// Each service running behind a fence that `action` over `forms` would run, once `coming`
/// is installed: each it names, or each its forms hold, with every other one in the profile
/// of a service one of those runs inside, which the engine starts with it.
fn needing(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
    coming: &[Installed],
) -> Result<Vec<String>, Box<Problem>> {
    let (manifest, mut plan) = super::resolved(ctx, forms)?;
    let installed: Vec<Installed> = crate::app::plugins::read(ctx)?
        .installed()
        .iter()
        .filter(|one| !coming.iter().any(|part| part.plugin == one.plugin))
        .chain(coming)
        .cloned()
        .collect();
    if let Action::Start(named) = action {
        if !named.is_empty() {
            let fenced = crate::app::project::guarded(ctx, &manifest, &installed).fenced;
            return Ok(named
                .iter()
                .filter(|one| fenced.contains(one))
                .cloned()
                .collect());
        }
    }
    let waiting: BTreeSet<String> = crate::settings::run::waiting(ctx, &manifest, &installed)
        .into_iter()
        .map(|one| one.service)
        .collect();
    plan.profiles
        .extend(coming.iter().map(crate::plugin::profile_of));
    Ok(behind_fences(ctx, &manifest, &installed, &plan)
        .into_iter()
        .filter(|service| !waiting.contains(service))
        .collect())
}

/// Each service `plan` runs behind a fence, `manifest`'s and `installed`'s alike: each in a
/// profile it activates or in that of a service one of its own runs inside, but each a
/// plugin stands in place of.
pub(super) fn behind_fences(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
    plan: &Plan,
) -> Vec<String> {
    let topology = crate::app::project::placed_on(ctx, manifest, installed);
    let hosting = crate::project::hosting(manifest, installed, &topology, &plan.services);
    let replaced = crate::app::targets::replaced_parts(ctx, manifest);
    crate::app::project::guarded(ctx, manifest, installed)
        .fenced
        .into_iter()
        .filter(|service| !replaced.contains(service))
        .filter(|service| {
            crate::project::profile_of(manifest, installed, service).is_some_and(|profile| {
                plan.profiles.contains(&profile) || hosting.contains(&profile)
            })
        })
        .collect()
}

/// Whether one of `needing` has a container here; none where the engine will not say.
async fn standing(ctx: &Ctx, needing: &[String]) -> bool {
    ctx.seams
        .engine
        .list(&ctx.settings.project)
        .await
        .is_ok_and(|held| held.iter().any(|one| needing.contains(&one.service)))
}

/// The refusal of a start whose services `needing` a fence cannot be shown to get one,
/// `unshown` saying whether the engine cannot hold the rules or could not be asked.
fn refusal(needing: &[String], unshown: Unshown) -> Problem {
    let services = needing.join(", ");
    let summary = match &unshown {
        Unshown::Cannot(_) => format!(
            "This engine's containers cannot hold the firewall rules these services run \
             behind: {services}, so nothing was changed"
        ),
        Unshown::Unasked(_) => format!(
            "Whether this engine can hold the firewall rules these services run behind could \
             not be asked: {services}, so nothing was changed"
        ),
    };
    Problem::declared(FENCE_UNHELD, summary).with_detail(unshown.why())
}
