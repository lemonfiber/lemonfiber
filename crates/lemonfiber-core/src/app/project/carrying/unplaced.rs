//! The services whose files only a container, or the record of one that is gone, leads to, and
//! whose version mounts nothing where they lie.

use super::refusing::{AGAIN, Refusal, not};
use super::{Mounting, Recorded, said};
use crate::app::Ctx;
use crate::error::Diagnose as _;
use crate::model::Uncarried;
use crate::nameless::{Volume, holds_files};
use crate::ports::docker::{Container, Nameless, Owner};

/// Each of `services` that kept files in a volume nobody named at a path `mounts` has no
/// directory for, or of which that cannot be told: the container of it among `containers` may
/// not go, and one that has none may not be started, which would be on an empty volume. Nothing
/// where the operator said that the files stay where they are.
pub(crate) async fn unplaced(
    ctx: &Ctx,
    services: &[String],
    containers: &[Container],
    mounts: &(dyn Fn(&str) -> Vec<Mounting> + Send + Sync),
) -> Vec<Uncarried> {
    let mut found = Vec::new();
    if ctx.carrying.lets_be() {
        return found;
    }
    for service in services {
        let mut own = containers.iter().filter(|one| !one.one_off);
        let container = own.find(|one| one.service == *service);
        let refusal = match one(ctx, service, container, &mounts(service)).await {
            Ok(None) => continue,
            Ok(Some(volume)) => sighted(&volume, container.is_some()),
            Err(refusal) => refusal,
        };
        found.push(not(service, &refusal));
    }
    found
}

/// The first volume of `service` that holds files and has no place among `mounts`.
async fn one(
    ctx: &Ctx,
    service: &str,
    container: Option<&Container>,
    mounts: &[Mounting],
) -> Result<Option<Nameless>, Refusal> {
    let volumes = ctx.seams.engine_volumes.as_ref();
    let had = match container {
        Some(container) => volumes.nameless(&container.id).await,
        None => Ok(Recorded::read(ctx)
            .map_err(|why| Refusal::over(&why))?
            .had(service)),
    };
    let had = had.map_err(|why| Refusal::over(&why.problem()))?;
    let owner = Owner {
        project: ctx.settings.project.clone(),
        service: service.to_owned(),
    };
    for volume in had {
        if mounts.iter().any(|mount| mount.at == said(&volume.at)) {
            continue;
        }
        let kept = volumes.kept(&volume.volume).await;
        if !kept.map_err(|why| Refusal::over(&why.problem()))? {
            continue;
        }
        let read = Volume {
            engine: volumes,
            name: &volume.volume,
        };
        let holds = holds_files(&read, &owner).await;
        if holds.map_err(|why| Refusal::new(why.to_string(), AGAIN))? {
            return Ok(Some(volume));
        }
    }
    Ok(None)
}

/// The refusal over `volume`, which the container of its service has where `is_its`.
fn sighted(volume: &Nameless, is_its: bool) -> Refusal {
    let (at, name) = (said(&volume.at), &volume.volume);
    if is_its {
        return Refusal::new(
            format!(
                "only its container leads to the files it keeps at {at}, in the Docker volume \
                 {name}, since this version of it mounts no directory there"
            ),
            "Nothing is lost: lemonfiber up starts it on its files again. To copy them out and \
             take the containers away, run lemonfiber uninstall services, which leaves them in \
             the volume where you add --leave-volumes",
        );
    }
    Refusal::new(
        format!(
            "the files it kept at {at} lie in the Docker volume {name}, its container is gone, \
             and this version of it mounts no directory there, so it would start without them"
        ),
        "Update it to a version that mounts a directory there, which brings them along, or \
         remove it, which copies them out",
    )
}
