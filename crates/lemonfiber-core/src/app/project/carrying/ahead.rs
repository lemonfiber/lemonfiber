//! What is going to be carried over, weighed before anything stops.

use std::path::PathBuf;

use super::refusing::{AGAIN, Refusal, not};
use super::{Mounting, One, Recorded, Standing, candidates, operators};
use crate::app::Ctx;
use crate::error::Diagnose as _;
use crate::model::Uncarried;
use crate::nameless::{files, weighed};
use crate::ports::docker::Nameless;

/// Each directory of `mounts` the files of a volume nobody named that `services` have, or had,
/// are to be carried into, with how many bytes they hold; nothing is stopped or written.
///
/// # Errors
///
/// The first service of which that cannot be told, with why.
pub(crate) async fn coming_along(
    ctx: &Ctx,
    services: &[String],
    mounts: &(dyn Fn(&str) -> Vec<Mounting> + Send + Sync),
) -> Result<Vec<(PathBuf, u64)>, Uncarried> {
    let mut coming = Vec::new();
    let Some(first) = services.first() else {
        return Ok(coming);
    };
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let containers = listed.map_err(|why| not(first, &Refusal::over(&why.problem())))?;
    let record = Recorded::read(ctx).map_err(|why| not(first, &Refusal::over(&why)))?;
    for service in services {
        let refused = |refusal: Refusal| not(service, &refusal);
        let container = containers
            .iter()
            .find(|one| one.service == *service && !one.one_off);
        let has = match container {
            Some(one) => ctx.seams.engine_volumes.nameless(&one.id).await,
            None => Ok(Vec::new()),
        };
        let has = has.map_err(|why| refused(Refusal::over(&why.problem())))?;
        let one = One {
            ctx,
            service,
            container,
            for_good: false,
        };
        let theirs = operators(ctx, service);
        let mut own = mounts(service);
        own.retain(|mount| !theirs.iter().any(|one| one.at == mount.at));
        for mount in own {
            for volume in candidates(&has, &record, (service, &mount)) {
                let weight = one.weight(&volume, &mount).await;
                if let Some(bytes) = weight.map_err(refused)? {
                    coming.push((mount.from.clone(), bytes));
                    break;
                }
            }
        }
    }
    Ok(coming)
}

impl One<'_> {
    /// How many bytes carrying `one` into `mount` takes: nothing where there is nothing to carry.
    async fn weight(&self, one: &Nameless, mount: &Mounting) -> Result<Option<u64>, Refusal> {
        let kept = self.ctx.seams.engine_volumes.kept(&one.volume).await;
        if !kept.map_err(|failure| Refusal::over(&failure.problem()))? {
            return Ok(None);
        }
        let holds = weighed(&self.volume(&one.volume), &self.owner())
            .await
            .map_err(|why| Refusal::new(why.to_string(), AGAIN))?;
        if files(&holds.taken) == 0 {
            return Ok(None);
        }
        let comes = match self.standing(&mount.from)? {
            Standing::Empty => true,
            Standing::Full => {
                self.container.is_some()
                    && self.is_ours(&one.volume, &mount.from)
                    && !self.is_same(&holds, &mount.from).await?
            }
        };
        Ok(comes.then(|| holds.taken.bytes()))
    }
}
