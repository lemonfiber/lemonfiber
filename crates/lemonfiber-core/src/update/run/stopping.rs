//! What an update stops, told before it is agreed to by the reading the run itself stops by:
//! everything that runs, for as long as its backup is made, or each service a move in place
//! takes the place of where it makes none.

use serde::Serialize;

use super::moving::{Moved, Read};
use crate::app::engine::Containers;
use crate::app::Ctx;

/// What the household misses while an update has its services stopped.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Missed {
    /// The one of `interrupts` that answers at the household's names, where one does: none of
    /// them answers while it is stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    /// The one of `interrupts` the household watches on, where one does: nobody watches while
    /// it is stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watching: Option<String>,
}

impl Missed {
    /// What it means for whoever watches, where the media server is stopped.
    #[must_use]
    pub fn stops_watching(&self) -> Option<String> {
        self.watching.as_deref().map(crate::model::nobody_watches)
    }
}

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

/// What the household misses while `interrupts` are stopped.
pub(super) fn missed(ctx: &Ctx, interrupts: &[String]) -> Missed {
    let stopped = |service: &String| interrupts.contains(service);
    Missed {
        proxy: crate::seed::run::proxying(ctx).filter(stopped),
        watching: crate::seed::run::watched_on(ctx).filter(stopped),
    }
}

#[cfg(test)]
mod tests;
