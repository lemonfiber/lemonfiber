//! What a start nobody is there to answer leaves out, so the rest of its forms start.

use super::installing::{offered, Offline};
use crate::app::Ctx;
use crate::error::Problem;

/// What a start at boot starts while installs wait or services stand `halfway`, a plugin's
/// whose update was cut off and is not put back: every service the forms hold, those an
/// installed plugin brings into their profiles among them, but each of those and every service
/// placed inside one's network, which Compose would otherwise start with it. Nothing where
/// neither is so, and with it the installs that wait, where any does.
///
/// Boot is no `up`: nobody is there to answer, and a machine left with nothing running
/// after a restart costs the household everything, so the rest of the forms start and
/// what waits is left for the operator.
///
/// # Errors
///
/// Where the forms or the stack's topology cannot be resolved.
pub(crate) async fn without_waiting(
    ctx: &Ctx,
    forms: &[String],
    halfway: &[String],
) -> Result<Option<(Vec<String>, Option<Offline>)>, Box<Problem>> {
    let (manifest, plan) = super::resolved(ctx, forms)?;
    let offline = Box::pin(offered(ctx, &plan)).await;
    if offline.is_none() && halfway.is_empty() {
        return Ok(None);
    }
    let topology = crate::app::project::topology(ctx, &manifest)?;
    let installs = offline.iter().flat_map(|offline| &offline.installs);
    let waiting = installs.map(|one| one.plugin.clone());
    let left = left_out(
        waiting.chain(halfway.iter().cloned()).collect(),
        &topology.placed,
    );
    let installed = super::estimating::beside(ctx, &[]);
    let started = super::estimating::Running::of(ctx, &manifest, (&installed, &[]), &plan)
        .started_without(&left);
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
