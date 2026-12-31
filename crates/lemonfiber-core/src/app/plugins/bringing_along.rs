//! What a plugin's services kept in volumes nobody named, carried over before an update or a
//! removal takes their containers off, and the refusal of either where that cannot be done.

use std::path::Path;

use super::super::project::{aimed, carried_over, unmounted, Mounting};
use super::super::Ctx;
use crate::error::codes::plugin::FILES_NOT_CARRIED;
use crate::error::{Problem, Remedy, State};
use crate::model::{CarriedOver, Outside};
use crate::plugin::{mount_tree, Installed, Register};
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

/// Carry over what the services of `was` kept in volumes nobody named, into what `would`, the
/// version that takes its place, mounts there.
///
/// # Errors
///
/// Where the files of one of them could not be carried over: what ran of them runs again, on
/// the volumes it had.
pub(super) async fn before_an_update(
    ctx: &Ctx,
    (was, would): (&Installed, &Installed),
    stack: &Path,
) -> Result<CarriedOver, Box<Problem>> {
    let going = services(was);
    let running = living(ctx, &going).await;
    let mounts = |service: &str| declared(would, stack, service);
    let over = carried_over(ctx, (&going, &[]), &mounts).await;
    let Some(refused) = over.uncarried.first() else {
        return Ok(over);
    };
    started_again(ctx, &running).await;
    Err(Box::new(kept(
        format!("{} {} was not updated", was.plugin, was.version),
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
pub(super) async fn before_a_removal(
    ctx: &Ctx,
    going: &Installed,
    stack: &Path,
) -> Result<CarriedOver, Box<Problem>> {
    let names = services(going);
    let running = living(ctx, &names).await;
    let had = had(ctx, &names).await;
    let mounts = |service: &str| {
        let mut mounts = declared(going, stack, service);
        let more: Vec<Mounting> = had
            .iter()
            .filter(|(whose, at)| whose == service && !mounts.iter().any(|one| one.at == *at))
            .filter_map(|(_, at)| unmounted(ctx, service, at))
            .collect();
        mounts.extend(more);
        mounts
    };
    let over = carried_over(ctx, (&names, &[]), &mounts).await;
    let refused = over
        .uncarried
        .first()
        .map(|one| (one.service.clone(), one.why.clone(), one.remedy.clone()))
        .or_else(|| over.outside.first().map(occupied));
    let Some((service, why, remedy)) = refused else {
        return Ok(over);
    };
    started_again(ctx, &running).await;
    Err(Box::new(
        kept(
            format!("{} was not removed", going.plugin),
            &service,
            &why,
            &remedy,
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

/// Each path inside a container of one of `services` a volume nobody named is mounted at, with
/// the service.
async fn had(ctx: &Ctx, services: &[String]) -> Vec<(String, String)> {
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let mut had = Vec::new();
    for container in listed.unwrap_or_default() {
        if container.one_off || !services.contains(&container.service) {
            continue;
        }
        let volumes = ctx.seams.engine_volumes.nameless(&container.id).await;
        let at = |one: crate::ports::docker::Nameless| one.at.display().to_string();
        had.extend(
            volumes
                .unwrap_or_default()
                .into_iter()
                .map(|one| (container.service.clone(), at(one))),
        );
    }
    had
}

/// Why the files of `outside` were not carried over: their place holds others.
fn occupied(outside: &Outside) -> (String, String, String) {
    (
        outside.service.clone(),
        format!(
            "{} holds other files already, and those in the volume {} would be left out",
            outside.to, outside.volume
        ),
        format!("Move what is in {} elsewhere", outside.to),
    )
}

/// Start the containers of `services` again, as they are.
async fn started_again(ctx: &Ctx, services: &[String]) {
    if services.is_empty() {
        return;
    }
    let command = aimed(ctx, services, &Action::Restart(services.to_vec()));
    let _ = ctx.seams.runner.run(&command).await;
}

/// The refusal of an act, `summary`, over the files `service` keeps, for `why`.
fn kept(summary: String, service: &str, why: &str, remedy: &str) -> Problem {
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
pub(super) fn with_filled(
    was: &Installed,
    would: &Installed,
    stack: &Path,
    over: &CarriedOver,
) -> Installed {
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
pub(super) fn on_record(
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
