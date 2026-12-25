//! What the baseline records of a part lemonfiber claimed: that it holds it, and the
//! install of the claiming plugin it holds it under, so a record left by one install never
//! speaks for another.

use crate::baseline::Baseline;
use crate::instant::Instant;
use crate::plugin::Installed;
use crate::ports::service::{Failure, Owner};

use super::{Ctx, FIELD, NOT_OURS, OURS};

/// The field of the baseline that records the install a part was claimed under: the
/// moment, in whole seconds, the plugin claiming it was installed or updated.
const UNDER: &str = "claimed-under";

/// The install made at `installed_at`, as the baseline records it.
fn stamp(installed_at: Option<Instant>) -> Option<String> {
    installed_at.map(|at| at.seconds().to_string())
}

/// Whether the baseline records lemonfiber holding the part `id`, claimed under the
/// install of its plugin made at `installed_at`. A record that names no install holds for
/// an install that names no moment, and for one made no later than the record was.
pub(crate) fn ours(baseline: &Baseline, id: &str, installed_at: Option<Instant>) -> bool {
    let under = match baseline.expected(id, UNDER) {
        Some(under) => stamp(installed_at).as_deref() == Some(under),
        None => installed_at.is_none_or(|made| {
            baseline
                .entry(id, FIELD)
                .is_some_and(|record| record.at >= made)
        }),
    };
    recorded_ours(baseline, id) && under
}

/// Whether the baseline records lemonfiber holding the part `id`, under whichever
/// install.
pub(crate) fn recorded_ours(baseline: &Baseline, id: &str) -> bool {
    baseline.expected(id, FIELD) == Some(OURS)
}

/// Record at `at` that lemonfiber holds the part `id`, under the install of its plugin
/// made at `installed_at`, where one is known.
pub(crate) fn record_ours(
    baseline: &mut Baseline,
    (id, installed_at): (&str, Option<Instant>),
    at: Instant,
) {
    baseline.record(id, FIELD, OURS, at);
    match stamp(installed_at) {
        Some(under) => baseline.record(id, UNDER, &under, at),
        None => baseline.forget(id, UNDER),
    }
}

/// Record at `at` that the part `id` lemonfiber claimed is not lemonfiber's.
pub(crate) fn record_not_ours(baseline: &mut Baseline, id: &str, at: Instant) {
    baseline.record(id, FIELD, NOT_OURS, at);
}

/// Whether `baseline` was changed at `at` by what `owner` says of the part `id`, claimed
/// under the install of its plugin made at `installed_at`: recorded as lemonfiber's under
/// that install where it says lemonfiber holds it, and as not lemonfiber's where the
/// baseline recorded it as lemonfiber's under any install and it says for certain anybody
/// or somebody else holds it.
pub(crate) fn reread(
    baseline: &mut Baseline,
    (id, installed_at, at): (&str, Option<Instant>, Instant),
    owner: Option<&Result<Owner, Failure>>,
) -> bool {
    match owner {
        Some(Ok(Owner::Ours)) if !ours(baseline, id, installed_at) => {
            record_ours(baseline, (id, installed_at), at);
            true
        }
        Some(Ok(Owner::Open | Owner::Theirs)) if recorded_ours(baseline, id) => {
            record_not_ours(baseline, id, at);
            true
        }
        _ => false,
    }
}

/// Forget, in the baseline, every record of who holds each service of `installed`, where
/// it is not a rehearsal and the baseline reads.
pub(crate) fn forgotten(ctx: &Ctx, installed: &Installed) {
    if ctx.dry_run {
        return;
    }
    let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
    let held = |baseline: &Baseline, id: &str| {
        baseline.expected(id, FIELD).is_some() || baseline.expected(id, UNDER).is_some()
    };
    let services: Vec<&str> = installed
        .services
        .iter()
        .map(|placed| placed.service.as_str())
        .filter(|id| held(&baseline, id))
        .collect();
    if lost || services.is_empty() {
        return;
    }
    for id in services {
        baseline.forget(id, FIELD);
        baseline.forget(id, UNDER);
    }
    super::super::save_baseline(ctx, &baseline);
}

/// Carry, in the baseline, every record that lemonfiber holds a service of `to` under the
/// install made at `from` over to the install `to` is, where it is not a rehearsal and the
/// baseline reads.
pub(crate) fn rebound(ctx: &Ctx, from: Option<Instant>, to: &Installed) {
    if ctx.dry_run {
        return;
    }
    let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
    let services: Vec<&str> = to
        .services
        .iter()
        .map(|placed| placed.service.as_str())
        .filter(|id| ours(&baseline, id, from) && !ours(&baseline, id, to.installed_at))
        .collect();
    if lost || services.is_empty() {
        return;
    }
    let at = ctx.stamp();
    for id in services {
        record_ours(&mut baseline, (id, to.installed_at), at);
    }
    super::super::save_baseline(ctx, &baseline);
}

#[cfg(test)]
mod tests;
