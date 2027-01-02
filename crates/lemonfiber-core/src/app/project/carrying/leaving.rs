//! What becomes of the files of services that go for good: carried into their own trees, or
//! named where they stay.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::refusing::{Refusal, after, not};
use super::{Mounting, Recorded, carried_as, said, unmounted};
use crate::app::Ctx;
use crate::error::Diagnose as _;
use crate::model::{CarriedOver, Outside, Uncarried};
use crate::nameless::{Volume, files, weighed};
use crate::ports::docker::Owner;

/// Carry over all that `services`, whose containers go for good, kept in volumes nobody named:
/// into what `mounts` says they mount there, or into a directory of the service's own tree
/// named after the path inside its container.
///
/// # Errors
///
/// The first service whose files could not be carried over, or whose place for them holds
/// others.
pub(crate) async fn into_their_trees(
    ctx: &Ctx,
    services: &[String],
    mounts: &(dyn Fn(&str) -> Vec<Mounting> + Send + Sync),
) -> Result<CarriedOver, Uncarried> {
    let mut places: BTreeMap<String, Vec<Mounting>> = BTreeMap::new();
    for service in services {
        let own = homes(ctx, service, (mounts(service), &[])).await?;
        places.insert(service.clone(), own);
    }
    let homes = |service: &str| places.get(service).cloned().unwrap_or_default();
    let mut over = carried_as(ctx, (services, &[]), &homes, true).await;
    if !over.uncarried.is_empty() {
        let refused = over.uncarried.swap_remove(0);
        return Err(after(refused, &over.carried));
    }
    match over.outside.first() {
        Some(outside) => Err(after(occupied(outside), &over.carried)),
        None => Ok(over),
    }
}

/// Each volume nobody named the containers of `services` have, or had where they are gone, with
/// the directory its files would be copied to: named for an act that leaves them there. One
/// that holds nothing is not named, and one that cannot be read is.
pub(crate) async fn left(ctx: &Ctx, services: &[String]) -> CarriedOver {
    let mut over = CarriedOver::default();
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    over.unasked = listed.is_err();
    let containers = listed.unwrap_or_default();
    let record = match Recorded::read(ctx) {
        Ok(record) => record,
        Err(why) => {
            let unread = "which volumes services had whose containers are gone could not be read, \
                          so none of those is named";
            ctx.narrator
                .say(&format!("{unread}: {}", why.summary))
                .await;
            Recorded::default()
        }
    };
    for service in services {
        let container = containers
            .iter()
            .find(|one| one.service == *service && !one.one_off);
        let had = match container {
            Some(one) => {
                let had = ctx.seams.engine_volumes.nameless(&one.id).await;
                over.unasked |= had.is_err();
                had.unwrap_or_default()
            }
            None => record.had(service),
        };
        let owner = Owner {
            project: ctx.settings.project.clone(),
            service: service.clone(),
        };
        for one in had {
            let volume = Volume {
                engine: ctx.seams.engine_volumes.as_ref(),
                name: &one.volume,
            };
            let holds = weighed(&volume, &owner).await;
            if holds.is_ok_and(|holds| files(&holds.taken) == 0) {
                continue;
            }
            let to = unmounted(ctx, service, &said(&one.at));
            let to = to.map_or_else(String::new, |place| place.from.display().to_string());
            over.left.push(Outside {
                service: service.clone(),
                volume: one.volume,
                beside: to.clone(),
                to,
            });
        }
    }
    over
}

/// `own`, what `service` mounts, with a directory of its own tree for each path it has a volume
/// nobody named at that neither `own` nor `handed`, the paths whose volume the next container
/// is handed, names.
///
/// # Errors
///
/// Where the engine does not say what it has, and where no directory can be named after a path.
pub(crate) async fn homes(
    ctx: &Ctx,
    service: &str,
    (mut own, handed): (Vec<Mounting>, &[PathBuf]),
) -> Result<Vec<Mounting>, Uncarried> {
    let refused = |refusal: Refusal| not(service, &refusal);
    for at in had(ctx, service).await.map_err(refused)? {
        let is_placed = own.iter().any(|one| one.at == at);
        if !is_placed && !handed.iter().any(|path| said(path) == at) {
            own.push(unmounted(ctx, service, &at).ok_or_else(|| refused(placeless(&at)))?);
        }
    }
    Ok(own)
}

/// Each path a volume nobody named is mounted at inside the container of `service`, or was
/// where it has none.
///
/// # Errors
///
/// Where the engine does not say, or the record cannot be read.
async fn had(ctx: &Ctx, service: &str) -> Result<Vec<String>, Refusal> {
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let container = listed
        .map_err(|failure| Refusal::over(&failure.problem()))?
        .into_iter()
        .find(|one| one.service == service && !one.one_off);
    let Some(container) = container else {
        let record = Recorded::read(ctx).map_err(|why| Refusal::over(&why))?;
        return Ok(record.paths(service));
    };
    let volumes = ctx.seams.engine_volumes.nameless(&container.id).await;
    let volumes = volumes.map_err(|failure| Refusal::over(&failure.problem()))?;
    Ok(volumes.iter().map(|one| said(&one.at)).collect())
}

/// The refusal over a volume mounted at `at`, which no directory can be named after.
fn placeless(at: &str) -> Refusal {
    Refusal::new(
        format!("no directory can be named after {at}, where its volume is mounted"),
        "Copy what you want to keep out of that directory of its container by hand",
    )
}

/// The refusal over `outside`, whose place holds other files.
fn occupied(outside: &Outside) -> Uncarried {
    Uncarried {
        service: outside.service.clone(),
        why: format!(
            "{} holds other files already, and those in the volume {} would be left out",
            outside.to, outside.volume
        ),
        remedy: format!("Move what is in {} elsewhere", outside.to),
    }
}
