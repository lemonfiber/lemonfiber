//! What an update stops, told before it is agreed to by the reading the run itself stops by:
//! everything that runs, for as long as its backup is made, or each service a move in place
//! takes the place of where it makes none.

use super::moving::{Moved, Read};
use crate::app::Ctx;
use crate::app::engine::Containers;

/// Each service `held` has a container for that the engine may still answer from: what the
/// stop before the backup stops, and what is started again after it.
pub(super) fn every(held: &Containers) -> Vec<String> {
    held.living().into_iter().collect()
}

/// Each running service a confirmed update stops: every one where it is `stopping` the stack
/// for its backup, and otherwise each that taking what `read` holds stops.
pub(super) async fn now(ctx: &Ctx, stopping: bool, read: &[Read]) -> Vec<String> {
    if !stopping && read.is_empty() {
        return Vec::new();
    }
    let mut running = every(&Containers::read(ctx).await);
    running.retain(|service| stopping || read.iter().any(|one| one.interrupts.contains(service)));
    running
}

/// What a run did stop: each of `backed_up`, stopped for its backup, or where it made none each
/// of `told` that taking a move `moved` says was taken stopped.
pub(super) fn ran(backed_up: Vec<String>, told: &[String], moved: &[Moved]) -> Vec<String> {
    if !backed_up.is_empty() {
        return backed_up;
    }
    told.iter()
        .filter(|service| {
            moved
                .iter()
                .any(|one| one.taken && one.service == **service)
        })
        .cloned()
        .collect()
}

/// The service that answers at the household's names, where `interrupts` holds it.
pub(super) fn proxy(ctx: &Ctx, interrupts: &[String]) -> Option<String> {
    crate::seed::run::proxying(ctx).filter(|proxy| interrupts.contains(proxy))
}

#[cfg(test)]
mod tests;
