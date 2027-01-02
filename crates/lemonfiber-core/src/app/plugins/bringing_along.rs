//! What a plugin's services kept in volumes nobody named, carried over before an update or a
//! removal takes their containers off, and the refusal of either where that cannot be done.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lemonfiber_manifest::container::Mount;

use super::super::Ctx;
use super::super::project::sparing::{marked, noted};
use super::super::project::{
    Mounting, after, came_along, carried_over, coming_along, homes, insiders_carried,
    into_their_trees, living, mounted, operators, started_again, unplaced, with_running_insiders,
};
use crate::error::codes::plugin::FILES_NOT_CARRIED;
use crate::error::{Problem, Remedy, State};
use crate::model::{CarriedOver, Spared, Uncarried};
use crate::plugin::{Installed, Placed, Register, mount_tree, told_apart};

/// Each directory `version` mounts into `service` from its own tree beneath `stack`.
fn declared(version: &Installed, stack: &Path, service: &str) -> Vec<Mounting> {
    version
        .services
        .iter()
        .filter(|placed| placed.service == service)
        .flat_map(|placed| crate::project::entry::mounts(&placed.fields.mount, placed.takes_data))
        .map(|mount| Mounting {
            from: mount_tree(stack, service).join(&mount.from),
            at: mount.to.clone(),
        })
        .collect()
}

/// Each service of `version`.
fn services(version: &Installed) -> Vec<String> {
    let placed = version.services.iter();
    placed.map(|placed| placed.service.clone()).collect()
}

/// Each service of `going` that `coming`, the version that takes its place, has too, whose
/// container has a volume nobody named that `coming` mounts nothing in the place of.
pub(super) async fn staying(
    ctx: &Ctx,
    (going, coming): (&Installed, &Installed),
    stack: &Path,
) -> Vec<String> {
    let mut both = services(going);
    let comes = services(coming);
    both.retain(|service| comes.contains(service));
    let mounts = |service: &str| declared(coming, stack, service);
    super::super::project::keeping(ctx, &both, &mounts).await
}

/// Before `coming` takes the place of what runs: carry over what each other service running in
/// the network of one of its services keeps in volumes nobody named, since its container goes
/// with the one whose network it is in.
///
/// # Errors
///
/// Where the files of one of them could not be carried over, before anything else changed: what
/// `unmade` says of it, for which service, and what lets it.
pub(super) async fn before_it_moves(
    ctx: &Ctx,
    coming: &Installed,
    unmade: &str,
) -> Result<(), Box<Problem>> {
    let mut over = insiders_carried(ctx, &services(coming)).await;
    let refused = std::mem::take(&mut over.uncarried).into_iter().next();
    let refused = refused.map(|one| after(one, &over.carried));
    ctx.carrying.noted(over);
    let Some(refused) = refused else {
        return Ok(());
    };
    let service = &refused.service;
    let summary = format!("{} {} {unmade}", coming.plugin, coming.version);
    Err(Box::new(
        kept(&summary, service, &refused.why, &refused.remedy).or_try(
            Remedy::new(format!(
                "Stop {service}, which leaves its files where they are, then ask for the same again. After that {service} stays off until its files can be copied, since its old container cannot be started again"
            ))
            .with_detail(format!("lemonfiber down --service {service}")),
        ),
    ))
}

/// Start again each service that ran in the network of one this act was to replace and does
/// not run now.
pub(super) async fn put_back(ctx: &Ctx) {
    let ran: Vec<String> = ctx.carrying.beside().into_iter().collect();
    if ran.is_empty() {
        return;
    }
    let running = living(ctx, &ran).await.unwrap_or_default();
    let off: Vec<String> = ran
        .into_iter()
        .filter(|service| !running.contains(service))
        .collect();
    started_again(ctx, Some(off)).await;
}

/// Each directory files are to be carried into out of volumes nobody named before `would` takes
/// the place of `was`, with how many bytes they hold: those of `was`, and those of every service
/// running in the network of one of either. Nothing is stopped or written.
///
/// # Errors
///
/// The first service of which that cannot be told, with why.
pub(super) async fn coming(
    ctx: &Ctx,
    (was, would): (&Installed, &Installed),
    stack: &Path,
) -> Result<Vec<(PathBuf, u64)>, Box<Problem>> {
    let refused = |unread: Uncarried| {
        let (from, to) = told_apart(was, would);
        let summary = format!("{} was not moved from {from} to {to}", was.plugin);
        Box::new(kept(&summary, &unread.service, &unread.why, &unread.remedy))
    };
    let comes = services(would);
    let (both, dropped): (Vec<String>, Vec<String>) = services(was)
        .into_iter()
        .partition(|service| comes.contains(service));
    let mut hosts = services(was);
    hosts.extend(comes);
    let mut beside = with_running_insiders(ctx, &hosts).await;
    beside.retain(|service| !hosts.contains(service));
    let mut places = BTreeMap::new();
    for service in dropped {
        let own = declared(was, stack, &service);
        let own = homes(ctx, &service, (own, &[])).await.map_err(refused)?;
        places.insert(service, own);
    }
    let left: Vec<String> = places.keys().cloned().collect();
    let homes = |service: &str| places.get(service).cloned().unwrap_or_default();
    let mounts = |service: &str| declared(would, stack, service);
    let written = |service: &str| mounted(ctx, service);
    let mut coming = coming_along(ctx, &both, &mounts).await.map_err(refused)?;
    let theirs = coming_along(ctx, &left, &homes).await;
    coming.extend(theirs.map_err(refused)?);
    let theirs = coming_along(ctx, &beside, &written).await;
    coming.extend(theirs.map_err(refused)?);
    Ok(coming)
}

/// Carry over what the services of `was` kept in volumes nobody named, into what `would`, the
/// version that takes its place, mounts there; for a service `would` has no more, into the
/// service's own tree.
///
/// # Errors
///
/// Where the files of one of them could not be carried over: what ran of them runs again, on
/// the volumes it had.
async fn before_an_update(
    ctx: &Ctx,
    (was, would): (&Installed, &Installed),
    stack: &Path,
) -> Result<CarriedOver, Box<Problem>> {
    let marks = [marked(was, stack), marked(would, stack)].concat();
    noted(ctx, &marks)?;
    let going = services(was);
    let running = living(ctx, &going).await;
    let comes = services(would);
    let (going, dropped): (Vec<String>, Vec<String>) = going
        .into_iter()
        .partition(|service| comes.contains(service));
    let had = |service: &str| declared(was, stack, service);
    let mounts = |service: &str| declared(would, stack, service);
    let refused = match into_their_trees(ctx, &dropped, &had).await {
        Err(refused) => refused,
        Ok(left) => {
            let mut over = left.and(carried_over(ctx, (&going, &[]), &mounts).await);
            if over.uncarried.is_empty() {
                over.lacking(&crate::plugin::indexes(would, stack));
                return Ok(over);
            }
            after(over.uncarried.swap_remove(0), &over.carried)
        }
    };
    started_again(ctx, running).await;
    Err(Box::new(kept(
        &format!("{} {} was not updated", was.plugin, was.version),
        &refused.service,
        &refused.why,
        &refused.remedy,
    )))
}

/// Carry over what the services of `going` kept in volumes nobody named: into what the version
/// installed mounts there, or into a directory of the service's own tree named after the path
/// inside its container. Nothing where the operator said that the files stay in the volumes.
///
/// # Errors
///
/// Where the files of one of them could not be carried over: what ran of them runs again, on
/// the volumes it had.
async fn before_a_removal(
    ctx: &Ctx,
    going: &Installed,
    stack: &Path,
) -> Result<CarriedOver, Box<Problem>> {
    let names = services(going);
    let running = living(ctx, &names).await;
    let mounts = |service: &str| declared(going, stack, service);
    let refused = match into_their_trees(ctx, &names, &mounts).await {
        Ok(over) => return Ok(over),
        Err(refused) => refused,
    };
    started_again(ctx, running).await;
    Err(Box::new(
        kept(
            &format!("{} was not removed", going.plugin),
            &refused.service,
            &refused.why,
            &refused.remedy,
        )
        .or_try(
            Remedy::new("Leave the files where they are, in a volume only Docker lists")
                .with_detail(format!(
                    "lemonfiber plugin remove {} --leave-volumes",
                    going.plugin
                )),
        ),
    ))
}

/// What becomes of the files of the services of `going` before their containers go for good:
/// carried over, or named where they stay as `leaves_volumes` says; with each directory people
/// put things in, which stays.
///
/// # Errors
///
/// As [`before_a_removal`] and [`left`].
pub(super) async fn before_it_goes(
    ctx: &Ctx,
    going: &Installed,
    leaves_volumes: bool,
) -> Result<(CarriedOver, Vec<Spared>), Box<Problem>> {
    let over = if leaves_volumes {
        super::super::project::left(ctx, &services(going)).await
    } else {
        let stack = super::super::project::directory(ctx).unwrap_or_default();
        before_a_removal(ctx, going, &stack).await?
    };
    Ok((over, left(ctx, going, true).await?))
}

/// Before the containers of `going`, which stays installed, come off: carry over what its
/// services kept in volumes nobody named into what it mounts there.
///
/// # Errors
///
/// Why the files of one of them could not be carried over, or that only its container leads to
/// them, with what to do: what ran of them runs again.
pub(crate) async fn before_it_comes_off(
    ctx: &Ctx,
    going: &Installed,
    stack: &Path,
) -> Result<(), String> {
    let names = services(going);
    let running = living(ctx, &names).await;
    let mounts = |service: &str| declared(going, stack, service);
    let mut over = carried_over(ctx, (&names, &[]), &mounts).await;
    let refused = match std::mem::take(&mut over.uncarried).into_iter().next() {
        Some(refused) => Some(refused),
        None => sightless(ctx, &names, &mounts).await,
    };
    let Some(refused) = refused.map(|one| after(one, &over.carried)) else {
        return Ok(());
    };
    started_again(ctx, running).await;
    Err(format!(
        "its containers stay, since the files {} keeps in a Docker volume without a name could \
         not be copied out first: {}. {}",
        refused.service, refused.why, refused.remedy
    ))
}

/// The first of `services` whose container alone leads to files it keeps, `mounts` having no
/// directory where they lie.
async fn sightless(
    ctx: &Ctx,
    services: &[String],
    mounts: &(dyn Fn(&str) -> Vec<Mounting> + Send + Sync),
) -> Option<Uncarried> {
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let placed = |service: &str| [mounts(service), operators(ctx, service)].concat();
    let found = unplaced(ctx, services, &listed.unwrap_or_default(), &placed).await;
    found.into_iter().next()
}

/// What `was` is once its files came along into what `would` mounts, the register that says so,
/// and each service whose container is only stopped, for `would` to take its volumes over.
///
/// # Errors
///
/// As [`before_it_moves`] and [`before_an_update`], and where the register cannot be written.
pub(super) async fn brought(
    ctx: &Ctx,
    (was, would): (&Installed, &Installed),
    (held, stack): (&Register, &Path),
    over: &mut CarriedOver,
) -> Result<(Installed, Register, Vec<String>), Box<Problem>> {
    before_it_moves(ctx, was, "was not updated").await?;
    *over = before_an_update(ctx, (was, would), stack).await?;
    let was = with_filled(was, would, stack, over);
    let held = on_record(ctx, held, &was, over)?;
    let staying = staying(ctx, (&was, would), stack).await;
    Ok((was, held, staying))
}

/// Each directory people put things in that belongs to a service of `going`, written down for
/// when `going` is not installed any more where `acting`.
///
/// # Errors
///
/// Where the record of them cannot be read or written.
pub(super) async fn left(
    ctx: &Ctx,
    going: &Installed,
    acting: bool,
) -> Result<Vec<Spared>, Box<Problem>> {
    if acting {
        let stack = super::super::project::directory(ctx).unwrap_or_default();
        noted(ctx, &marked(going, &stack))?;
    }
    let names = services(going);
    let mut told = super::super::project::sparing::told(ctx).await?;
    told.retain(|one| names.contains(&one.service));
    Ok(told)
}

/// The refusal of an act, `summary`, over the files `service` keeps, for `why`.
fn kept(summary: &str, service: &str, why: &str, remedy: &str) -> Problem {
    Problem::new(
        FILES_NOT_CARRIED,
        format!("{summary}: the files {service} keeps could not come along"),
        format!(
            "{service} keeps files in a Docker volume without a name, and taking its container \
             off would lose sight of them. Its container and its volume are as they were."
        ),
        Remedy::new(remedy),
    )
    .with_detail(why.to_owned())
    .in_state(State::Actionable)
}

/// The refusal of putting `version` on where it can mount nothing for the files in `at`.
fn unseen(version: &str, at: &Path) -> Problem {
    Problem::new(
        FILES_NOT_CARRIED,
        format!(
            "{version} would start without the files in {}",
            at.display()
        ),
        "They were copied there out of a Docker volume without a name, and that version can be \
         given no mount where the volume was. They stay where they are.",
        Remedy::new(
            "Stay on the version that runs, or update to one that mounts a directory there",
        ),
    )
    .in_state(State::Actionable)
}

/// `was` with each mount of `would` whose directory `over` filled, so that it finds its files
/// there where it is put back.
fn with_filled(was: &Installed, would: &Installed, stack: &Path, over: &CarriedOver) -> Installed {
    with_mounts(was, would, stack, &|_, at| {
        let at = at.display().to_string();
        over.carried.iter().any(|one| one.to == at)
    })
}

/// `would`, a version that comes back in place of `now`, with each directory `now` mounts that
/// people put things in and that holds something, where `would` mounts nothing in its place, so
/// that what is in there is seen in it too.
///
/// # Errors
///
/// Where which directories people put things in cannot be read.
pub(super) fn with_what_people_put(
    ctx: &Ctx,
    (now, would): (&Installed, &Installed),
    stack: &Path,
) -> Result<Installed, Box<Problem>> {
    let standing = super::super::project::sparing::standing(ctx)?;
    Ok(with_mounts(would, now, stack, &|placed, at| {
        standing.iter().any(|one| one == at) && !mounts_over(placed, at, stack)
    }))
}

/// `version`, which is put on, with a mount for each directory of its services' own trees that
/// files were carried into out of a volume it had and that it mounts nothing for, at the path
/// the volume had: its image would make an empty volume there.
///
/// # Errors
///
/// Where which directories people put things in cannot be read, and where the version can take
/// no mount at such a path: it would start without those files.
pub(super) fn with_what_came_along(
    ctx: &Ctx,
    version: &Installed,
    stack: &Path,
) -> Result<Installed, Box<Problem>> {
    let standing = super::super::project::sparing::standing(ctx)?;
    let mut version = version.clone();
    let called = format!("{} {}", version.plugin, version.version);
    for placed in &mut version.services {
        let own = mount_tree(stack, &placed.service);
        for at in &standing {
            let Some(from) = at.strip_prefix(&own).ok().and_then(Path::to_str) else {
                continue;
            };
            let to = format!("/{from}");
            let is_placed = mounts_over(placed, at, stack)
                || placed.fields.mount.iter().any(|mount| mount.to == to);
            if from.is_empty() || is_placed || !came_along(ctx, at) {
                continue;
            }
            placed.fields.mount.push(Mount {
                from: from.to_owned(),
                to,
                ro: false,
                spared: true,
                state: None,
                index: None,
            });
            if !crate::plugin::sound(placed) {
                return Err(Box::new(unseen(&called, at)));
            }
        }
    }
    Ok(version)
}

/// Whether `placed` mounts `at` already.
fn mounts_over(placed: &Placed, at: &Path, stack: &Path) -> bool {
    let own = mount_tree(stack, &placed.service);
    let mut mounts = placed.fields.mount.iter();
    mounts.any(|mount| own.join(&mount.from) == at)
}

/// `version` with each mount `other` gives the same service whose directory `is_filled`, where
/// `version` can take it.
fn with_mounts(
    version: &Installed,
    other: &Installed,
    stack: &Path,
    is_filled: &dyn Fn(&Placed, &Path) -> bool,
) -> Installed {
    let mut version = version.clone();
    for placed in &mut version.services {
        let own = mount_tree(stack, &placed.service);
        let its = other.services.iter();
        let mounts = its
            .filter(|one| one.service == placed.service)
            .flat_map(|one| &one.fields.mount);
        for mount in mounts {
            if placed.fields.mount.contains(mount) || !is_filled(placed, &own.join(&mount.from)) {
                continue;
            }
            placed.fields.mount.push(mount.clone());
            if !crate::plugin::sound(placed) {
                placed.fields.mount.pop();
            }
        }
    }
    version
}

/// Keep `was` on record as it is now, where `over` filled a mount of it: whatever ends what
/// comes next, what is installed finds its files.
///
/// # Errors
///
/// Where the record cannot be written.
fn on_record(
    ctx: &Ctx,
    held: &Register,
    was: &Installed,
    over: &CarriedOver,
) -> Result<Register, Box<Problem>> {
    let mut held = held.clone();
    if !over.carried.is_empty() {
        held.replace(was.clone());
        crate::app::record::keep(super::kept_at(ctx).as_deref(), &held)?;
    }
    Ok(held)
}
