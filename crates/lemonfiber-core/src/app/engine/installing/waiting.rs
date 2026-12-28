//! What a start at boot leaves out while an install waits for its answer.

use super::{offered, Offline};
use crate::app::engine::{estimating, resolved};
use crate::app::Ctx;
use crate::error::Problem;

/// What a start at boot starts while installs wait: every service the forms hold, those an
/// installed plugin brings into their profiles among them, but each
/// part awaiting its install and every service placed inside one's network, which Compose
/// would otherwise start with it. Nothing where no install waits.
///
/// Boot is no `up`: nobody is there to answer, and a machine left with nothing running
/// after a restart costs the household everything, so the rest of the forms start and
/// the waiting install is left for the operator to answer.
///
/// # Errors
///
/// Where the forms or the stack's topology cannot be resolved.
pub(crate) async fn without_waiting(
    ctx: &Ctx,
    forms: &[String],
) -> Result<Option<(Vec<String>, Offline)>, Box<Problem>> {
    let (manifest, plan) = resolved(ctx, forms)?;
    let Some(offline) = Box::pin(offered(ctx, &plan)).await else {
        return Ok(None);
    };
    let topology = crate::app::project::topology(ctx, &manifest)?;
    let left = left_out(
        offline
            .installs
            .iter()
            .map(|one| one.plugin.clone())
            .collect(),
        &topology.placed,
    );
    let installed = estimating::beside(ctx, &[]);
    let started =
        estimating::Running::of(ctx, &manifest, (&installed, &[]), &plan).started_without(&left);
    Ok(Some((started, offline)))
}

/// `waiting`, and every service `placed` puts inside the network of one of them or of a
/// service already left out, which Compose would start along with it.
#[must_use]
pub(crate) fn left_out(
    mut waiting: Vec<String>,
    placed: &std::collections::BTreeMap<String, crate::topology::Placed>,
) -> Vec<String> {
    loop {
        let inside: Vec<String> = placed
            .iter()
            .filter_map(|(service, placed)| match placed {
                crate::topology::Placed::Inside(host) if waiting.contains(host) => {
                    Some(service.clone())
                }
                _ => None,
            })
            .filter(|service| !waiting.contains(service))
            .collect();
        if inside.is_empty() {
            return waiting;
        }
        waiting.extend(inside);
    }
}
