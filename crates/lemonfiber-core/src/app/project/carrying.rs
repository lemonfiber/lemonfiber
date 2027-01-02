//! The files a service kept in a volume nobody named, carried into the mount the version that
//! is to run declares in its place, before the container that points to the volume goes.
//!
//! Which volumes a container has is written down before it goes, whether or not anything is
//! mounted in their place yet: once it is gone, nothing else says whose they are. A service
//! whose files cannot be carried over keeps its container and its volume, and what is asked of
//! every other service goes on.

use std::path::{Path, PathBuf};

use crate::app::Ctx;
use crate::error::Diagnose as _;
use crate::model::CarriedOver;
use crate::ports::docker::Failure;
use crate::project::entry::MOUNT_TREE;

mod again;
mod ahead;
mod found;
mod leaving;
mod moving;
mod noting;
mod one;
mod recorded;
mod refusing;
mod unplaced;
pub(crate) use again::{living, started_again};
pub(crate) use ahead::coming_along;
use found::forgotten;
pub(crate) use found::{Unseen, adrift, told, unrecorded, unseen};
pub(crate) use leaving::{homes, into_their_trees, left};
pub use noting::Carrying;
pub(crate) use one::came_along;
use one::{Load, One};
use recorded::{Recorded, said};
pub(crate) use refusing::after;
use refusing::{Refusal, not};
pub(crate) use unplaced::unplaced;

/// What an earlier copy the service did not go on in is called, before the moment it was set
/// aside.
pub(crate) const ASIDE: &str = ".kept-";

/// A directory of a service's own, and the path inside its container it is mounted at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mounting {
    /// The directory on this machine.
    pub(crate) from: PathBuf,
    /// The path inside the container.
    pub(crate) at: String,
}

/// Each directory of its own the project as written mounts into `service`.
pub(crate) fn mounted(ctx: &Ctx, service: &str) -> Vec<Mounting> {
    let Some(directory) = super::directory(ctx) else {
        return Vec::new();
    };
    let text = std::fs::read_to_string(directory.join(crate::project::FILE)).unwrap_or_default();
    crate::project::document::mounts(&text, service)
        .into_iter()
        .map(|(from, at)| Mounting {
            from: directory.join(from.strip_prefix("./").unwrap_or(&from)),
            at,
        })
        .collect()
}

/// Before the containers of `going` are taken away and before anything of `starting` is
/// started: write down which volumes nobody named each container has, and carry the files of
/// each over where `mounts` names a directory of the service's own for its path that holds
/// nothing yet, stopping the service first. What a container that is gone already had is read
/// off the record.
pub(crate) async fn carried_over(
    ctx: &Ctx,
    sets: (&[String], &[String]),
    mounts: &(dyn Fn(&str) -> Vec<Mounting> + Send + Sync),
) -> CarriedOver {
    carried_as(ctx, sets, mounts, false).await
}

/// [`carried_over`], where the services of `going` are gone for good where `for_good`: then
/// nothing the operator mounts keeps their files from coming along, and a place that holds
/// others is not one the operator was told of.
async fn carried_as(
    ctx: &Ctx,
    (going, starting): (&[String], &[String]),
    mounts: &(dyn Fn(&str) -> Vec<Mounting> + Send + Sync),
    for_good: bool,
) -> CarriedOver {
    let mut over = CarriedOver::default();
    if ctx.carrying.lets_be() {
        return over;
    }
    let containers = match ctx.seams.engine.list(&ctx.settings.project).await {
        Ok(listed) => listed,
        Err(failure) => return unasked(going, &failure),
    };
    forgotten(ctx).await;
    let mut services = going.to_vec();
    services.extend(starting.iter().filter(|one| !going.contains(one)).cloned());
    for service in &services {
        let container = containers
            .iter()
            .find(|one| one.service == *service && !one.one_off);
        if container.is_some() && !going.contains(service) {
            continue;
        }
        let one = One {
            ctx,
            service,
            container,
            for_good,
        };
        if let Err(refusal) = one.carried(&mounts(service), &mut over).await {
            over.uncarried.push(not(service, &refusal));
            if container.is_none() {
                ctx.carrying.left_out(service);
            }
        }
    }
    over
}

/// What carrying over the files of `services` comes to where the engine does not say what runs,
/// for `failure`: none of them was.
pub(crate) fn unasked(services: &[String], failure: &Failure) -> CarriedOver {
    let refusal = Refusal::over(&failure.problem());
    CarriedOver {
        uncarried: services.iter().map(|one| not(one, &refusal)).collect(),
        ..CarriedOver::default()
    }
}

/// Where the files of a volume `service` had at `at` can be copied out to by hand while it has
/// `to` in its place: beside that where it is of the service's own tree, and otherwise into that
/// tree.
fn beside(ctx: &Ctx, service: &str, (at, to): (&str, &str)) -> String {
    let own = super::directory(ctx).unwrap_or_default();
    if Path::new(to).starts_with(own.join(MOUNT_TREE)) {
        return format!("{to}-from-volume");
    }
    let place = unmounted(ctx, service, at);
    place.map_or_else(String::new, |place| place.from.display().to_string())
}

/// Each mount the operator's overlay gives `service`: what it mounts, and the path inside the
/// container.
pub(crate) fn operators(ctx: &Ctx, service: &str) -> Vec<Mounting> {
    let directory = super::directory(ctx).unwrap_or_default();
    crate::project::overlay::mounted(&super::overlays(ctx), service)
        .into_iter()
        .map(|(source, target)| Mounting {
            from: match source.strip_prefix("./") {
                Some(beneath) => directory.join(beneath),
                None => PathBuf::from(source),
            },
            at: said(Path::new(&target)),
        })
        .collect()
}

/// Each of `services` whose container has a volume nobody named at a path `mounts` has no
/// directory for, or of which the engine does not say: a container that takes its place has to
/// be handed the volume, or it starts on an empty one.
pub(crate) async fn keeping(
    ctx: &Ctx,
    services: &[String],
    mounts: &(dyn Fn(&str) -> Vec<Mounting> + Send + Sync),
) -> Vec<String> {
    let Ok(listed) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return services.to_vec();
    };
    let mut keeping = Vec::new();
    for one in listed {
        if one.one_off || !services.contains(&one.service) {
            continue;
        }
        let declared = mounts(&one.service);
        let had = ctx.seams.engine_volumes.nameless(&one.id).await;
        let is_kept = had.map_or(true, |had| {
            had.iter()
                .any(|volume| !declared.iter().any(|mount| mount.at == said(&volume.at)))
        });
        if is_kept {
            keeping.push(one.service);
        }
    }
    keeping
}

/// The directory of `service` its files at `at` go to where the version installed mounts
/// nothing there, or nothing where `at` is no path a service mounts at.
fn unmounted(ctx: &Ctx, service: &str, at: &str) -> Option<Mounting> {
    let inside = at.strip_prefix('/')?;
    lemonfiber_manifest::container::is_source(inside).then_some(())?;
    Some(Mounting {
        from: super::directory(ctx)?
            .join(MOUNT_TREE)
            .join(service)
            .join(inside),
        at: at.to_owned(),
    })
}

#[cfg(test)]
mod tests;
