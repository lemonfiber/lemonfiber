//! The services owed a restart: each handed something it reads only as it starts, noted
//! before it is handed over and let go of once the service has started again. What such a
//! service answers afterwards is what was written to it, whether or not it runs with it, so
//! a restart that did not come through is told by this note alone.

use std::collections::BTreeSet;

use crate::app::record::{beside, changed};
use crate::app::targets::beside_env;
use crate::app::Ctx;
use crate::config::paths::OWED_RESTARTS as RECORD;
use crate::error::Problem;

/// Whether `service` is owed a restart.
pub(in crate::seed::run) fn owes(ctx: &Ctx, service: &str) -> bool {
    beside::<BTreeSet<String>>(ctx, RECORD).contains(service)
}

/// Note that `service` is owed a restart, where there is anywhere to keep it.
///
/// # Errors
///
/// Where the note cannot be written.
pub(in crate::seed::run) fn noted(ctx: &Ctx, service: &str) -> Result<(), Box<Problem>> {
    if beside_env(ctx, RECORD).is_none() {
        return Ok(());
    }
    changed(ctx, RECORD, &mut |owed: &mut BTreeSet<String>| {
        owed.insert(service.to_owned());
    })
}

/// Let go of the note that `service` is owed a restart. One that cannot be let go of has it
/// started once more.
pub(in crate::seed::run) fn settled(ctx: &Ctx, service: &str) {
    let _ = changed(ctx, RECORD, &mut |owed: &mut BTreeSet<String>| {
        owed.remove(service);
    });
}

/// Let go of the note of each of `services`, whose container was taken away: one created in
/// its place reads what was written as it starts, and one that is gone reads nothing.
pub(crate) fn taken_away<'a>(ctx: &Ctx, services: impl Iterator<Item = &'a str>) {
    let owed: BTreeSet<String> = beside(ctx, RECORD);
    for service in services.filter(|service| owed.contains(*service)) {
        settled(ctx, service);
    }
}
