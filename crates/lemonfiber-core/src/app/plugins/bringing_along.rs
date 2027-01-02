//! What a plugin's services kept in volumes nobody named, carried over before an update or a
//! removal takes their containers off, and the refusal of either where that cannot be done.

use std::path::Path;

use super::super::Ctx;
use super::super::project::sparing::{marked, noted};
use super::super::project::{Mounting, aimed, carried_over, insiders_carried, into_their_trees};
use crate::error::codes::plugin::FILES_NOT_CARRIED;
use crate::error::{Problem, Remedy, State};
use crate::model::{CarriedOver, Spared};
use crate::plugin::{Installed, Register, mount_tree};
use crate::ports::docker::Lifecycle;
use crate::stack::compose::Action;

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

/// Each of `services` whose container runs.
async fn living(ctx: &Ctx, services: &[String]) -> Vec<String> {
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    listed
        .unwrap_or_default()
        .into_iter()
        .filter(|one| !one.one_off && one.lifecycle == Lifecycle::Running)
        .map(|one| one.service)
        .filter(|service| services.contains(service))
        .collect()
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
    let running = living(ctx, &ran).await;
    let off: Vec<String> = ran
        .into_iter()
        .filter(|service| !running.contains(service))
        .collect();
    started_again(ctx, &off).await;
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
                return Ok(over);
            }
            over.uncarried.swap_remove(0)
        }
    };
    started_again(ctx, &running).await;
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
    started_again(ctx, &running).await;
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
/// services kept in volumes nobody named into what it mounts there, and write every other such
/// volume down, for whatever takes the plugin away later.
///
/// # Errors
///
/// Why the files of one of them could not be carried over, with what to do: what ran of them
/// runs again.
pub(crate) async fn before_it_comes_off(
    ctx: &Ctx,
    going: &Installed,
    stack: &Path,
) -> Result<(), String> {
    let names = services(going);
    let running = living(ctx, &names).await;
    let mounts = |service: &str| declared(going, stack, service);
    let over = carried_over(ctx, (&names, &[]), &mounts).await;
    let Some(refused) = over.uncarried.first() else {
        return Ok(());
    };
    started_again(ctx, &running).await;
    Err(format!(
        "its containers stay, since the files {} keeps in a Docker volume without a name could \
         not be copied out first: {}. {}",
        refused.service, refused.why, refused.remedy
    ))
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

/// Start the containers of `services` again, as they are.
async fn started_again(ctx: &Ctx, services: &[String]) {
    if services.is_empty() {
        return;
    }
    let _ = crate::app::project::created_anew(ctx, services).await;
    let command = aimed(ctx, services, &Action::Restart(services.to_vec()));
    let _ = ctx.seams.runner.run(&command).await;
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

/// `was` with each mount of `would` whose directory `over` filled, so that it finds its files
/// there where it is put back.
fn with_filled(was: &Installed, would: &Installed, stack: &Path, over: &CarriedOver) -> Installed {
    let mut was = was.clone();
    for placed in &mut was.services {
        let own = mount_tree(stack, &placed.service);
        let filled = would
            .services
            .iter()
            .filter(|coming| coming.service == placed.service)
            .flat_map(|coming| &coming.fields.mount)
            .filter(|mount| {
                let at = own.join(&mount.from).display().to_string();
                over.carried.iter().any(|one| one.to == at)
            });
        for mount in filled {
            if !placed.fields.mount.contains(mount) {
                placed.fields.mount.push(mount.clone());
                if !crate::plugin::sound(placed) {
                    placed.fields.mount.pop();
                }
            }
        }
    }
    was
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
