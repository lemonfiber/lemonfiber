//! What the baseline records of a part lemonfiber claimed: that it holds it, and the
//! install of the claiming plugin it holds it under, so a record left by one install never
//! speaks for another.

use crate::baseline::Baseline;
use crate::config::paths::BASELINE;
use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::plugin::Installed;
use crate::ports::service::{Failure, Owner};

use super::{Ctx, FIELD, NOT_OURS, OURS};

/// The field of the baseline that records the install a part was claimed under: the
/// moment, in whole seconds, the plugin claiming it was installed or updated.
pub(crate) const UNDER: &str = "claimed-under";

/// The field of the baseline that records that somebody else holds a part.
pub(crate) const ELSEWHERE: &str = "held-elsewhere";

/// What [`ELSEWHERE`] records of such a part.
const SOMEBODY_ELSE: &str = "somebody-else";

/// The field of the baseline that records that a part was held, and that who holds it now is to
/// be asked again: its state or its version was put in place of what that was recorded of.
pub(crate) const UNKNOWN: &str = "holder-unknown";

/// What [`UNKNOWN`] records of such a part.
const TO_ASK: &str = "to-ask";

/// The field of the baseline that records that a part somebody else holds stays open to the
/// household, as it was when lemonfiber held it. One lemonfiber holds is open, and any other
/// is closed.
pub(crate) const OPEN: &str = "left-open";

/// What [`OPEN`] records of such a part.
const TO_THE_HOUSEHOLD: &str = "to-the-household";

/// Every field that says who holds a part and whether it is open.
const FIELDS: [&str; 5] = [FIELD, UNDER, ELSEWHERE, UNKNOWN, OPEN];

/// Every field that says so for certain: not that who holds a part is to be asked again.
const CERTAIN: [&str; 4] = [FIELD, UNDER, ELSEWHERE, OPEN];

/// Forget who holds the part `id`, and record at `at` that it is to be asked again.
pub(super) fn record_unknown(baseline: &mut Baseline, id: &str, at: Instant) {
    for field in FIELDS {
        baseline.forget(id, field);
    }
    baseline.record(id, UNKNOWN, TO_ASK, at);
}

/// Whether who holds the part `id` is to be asked again.
pub(crate) fn to_ask(ctx: &Ctx, id: &str) -> bool {
    let (baseline, _) = super::super::load_baseline(ctx).starting();
    baseline.expected(id, UNKNOWN).is_some()
}

/// The install made at `installed_at`, as the baseline records it.
fn stamp(installed_at: Option<Instant>) -> Option<String> {
    installed_at.map(|at| at.seconds().to_string())
}

/// Whether the baseline records lemonfiber holding the part `id`, claimed under the
/// install of its plugin made at `installed_at`. A record that names no install holds for
/// every install.
pub(crate) fn ours(baseline: &Baseline, id: &str, installed_at: Option<Instant>) -> bool {
    recorded_ours(baseline, id) && under(baseline, id, installed_at)
}

/// Whether what the baseline records of the part `id` speaks for the install of its plugin made
/// at `installed_at`.
fn under(baseline: &Baseline, id: &str, installed_at: Option<Instant>) -> bool {
    baseline
        .expected(id, UNDER)
        .is_none_or(|under| stamp(installed_at).as_deref() == Some(under))
}

/// Whether the baseline records the part `id`, of the install of its plugin made at
/// `installed_at`, as open to the household: lemonfiber holds it, or it was open when somebody
/// else came to hold it.
pub(crate) fn open(baseline: &Baseline, id: &str, installed_at: Option<Instant>) -> bool {
    ours(baseline, id, installed_at)
        || (baseline.expected(id, OPEN).is_some() && under(baseline, id, installed_at))
}

/// Whether the baseline records lemonfiber holding the part `id`, under whichever
/// install.
pub(crate) fn recorded_ours(baseline: &Baseline, id: &str) -> bool {
    baseline.expected(id, FIELD) == Some(OURS)
}

/// Whether the baseline records lemonfiber holding the part `id` under no install.
pub(crate) fn unstamped(baseline: &Baseline, id: &str) -> bool {
    recorded_ours(baseline, id) && baseline.expected(id, UNDER).is_none()
}

/// Record at `at` that lemonfiber holds the part `id`, under the install of its plugin
/// made at `installed_at`, where one is known.
pub(crate) fn record_ours(
    baseline: &mut Baseline,
    (id, installed_at): (&str, Option<Instant>),
    at: Instant,
) {
    baseline.record(id, FIELD, OURS, at);
    baseline.forget(id, UNKNOWN);
    baseline.forget(id, OPEN);
    record_under(baseline, (id, installed_at), at);
}

/// Record at `at` that what the baseline says of the part `id` speaks for the install of its
/// plugin made at `installed_at`, where one is known, and for every install otherwise.
pub(super) fn record_under(
    baseline: &mut Baseline,
    (id, installed_at): (&str, Option<Instant>),
    at: Instant,
) {
    match stamp(installed_at) {
        Some(under) => baseline.record(id, UNDER, &under, at),
        None => baseline.forget(id, UNDER),
    }
}

/// Record at `at` that the part `id` lemonfiber claimed is not lemonfiber's, and closed to the
/// household.
pub(crate) fn record_not_ours(baseline: &mut Baseline, id: &str, at: Instant) {
    baseline.record(id, FIELD, NOT_OURS, at);
    baseline.forget(id, OPEN);
}

/// Record at `at` that the part `id` lemonfiber claimed under the install of its plugin made at
/// `installed_at` is somebody else's: open to the household where it was, and closed where it
/// was not.
pub(crate) fn record_theirs(
    baseline: &mut Baseline,
    (id, installed_at): (&str, Option<Instant>),
    at: Instant,
) {
    let open = open(baseline, id, installed_at);
    record_not_ours(baseline, id, at);
    if open {
        baseline.record(id, OPEN, TO_THE_HOUSEHOLD, at);
    }
}

/// Write down that each of `parts` is closed to the household; nothing where none was left open.
///
/// # Errors
///
/// Why it could not be written.
pub(crate) fn closing(ctx: &Ctx, parts: &[String]) -> Result<(), crate::config::store::Failure> {
    let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
    let open: Vec<&String> = parts
        .iter()
        .filter(|id| baseline.expected(id, OPEN).is_some())
        .collect();
    if lost || open.is_empty() {
        return Ok(());
    }
    for id in open {
        baseline.forget(id, OPEN);
    }
    super::super::written_baseline(ctx, &baseline)
}

/// That the record of who holds each part is there and could not be read, naming it; nothing
/// where it was read or is not there.
pub(crate) fn unread_record(ctx: &Ctx) -> Option<String> {
    let (_, lost) = super::super::load_baseline(ctx).starting();
    let at = crate::app::targets::beside_env(ctx, BASELINE).filter(|_| lost)?;
    Some(format!(
        "lemonfiber's record of who holds its parts, {}, could not be read",
        at.display()
    ))
}

/// Whether each part may be held: recorded so, by lemonfiber under whichever install or by
/// somebody else, or to be asked again; each may where the baseline does not read, since nothing
/// then says that a part that ran is not held.
pub(crate) fn may_be_held(ctx: &Ctx) -> impl Fn(&str) -> bool {
    let (baseline, unread) = super::super::load_baseline(ctx).starting();
    move |id| {
        let recorded = |field| baseline.expected(id, field).is_some();
        unread || recorded_ours(&baseline, id) || recorded(ELSEWHERE) || recorded(UNKNOWN)
    }
}

/// Whether each part is recorded as somebody else's.
pub(crate) fn elsewhere(ctx: &Ctx) -> impl Fn(&str) -> bool {
    let (baseline, _) = super::super::load_baseline(ctx).starting();
    move |id| baseline.expected(id, ELSEWHERE).is_some()
}

/// Whether `baseline` was changed at `at` by recording whether somebody else holds the part
/// `id`, which has just said for certain who does.
pub(super) fn record_elsewhere(baseline: &mut Baseline, id: &str, held: bool, at: Instant) -> bool {
    let unknown = baseline.expected(id, UNKNOWN).is_some();
    baseline.forget(id, UNKNOWN);
    if baseline.expected(id, ELSEWHERE).is_some() == held {
        return unknown;
    }
    if held {
        baseline.record(id, ELSEWHERE, SOMEBODY_ELSE, at);
    } else {
        baseline.forget(id, ELSEWHERE);
    }
    true
}

/// Write down now that lemonfiber holds the part `id` under the install of its plugin made at
/// `installed_at`, before the code it was claimed with is forgotten.
pub(super) fn claimed_now(ctx: &Ctx, (id, installed_at): (&str, Option<Instant>)) {
    let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
    if !lost {
        record_ours(&mut baseline, (id, installed_at), ctx.stamp());
        super::super::save_baseline(ctx, &baseline);
    }
}

/// Whether `baseline` was changed at `at` by what `owner` says of the part `id`, claimed
/// under the install of its plugin made at `installed_at`: recorded as lemonfiber's under
/// that install where it says lemonfiber holds it and the baseline does not already record
/// exactly that, a record naming no install included, and as not lemonfiber's where the
/// baseline recorded it as lemonfiber's under any install, or left open, and it says for certain
/// anybody may take it, or somebody else holds it; and somebody else recorded as holding it, or
/// no longer, where it
/// says so for certain.
pub(crate) fn reread(
    baseline: &mut Baseline,
    (id, installed_at, at): (&str, Option<Instant>, Instant),
    owner: Option<&Result<Owner, Failure>>,
) -> bool {
    let under = baseline.expected(id, UNDER) == stamp(installed_at).as_deref();
    let left_open = baseline.expected(id, OPEN).is_some();
    let elsewhere = match owner {
        Some(Ok(owner @ (Owner::Ours | Owner::Open | Owner::Theirs))) => {
            record_elsewhere(baseline, id, *owner == Owner::Theirs, at)
        }
        _ => false,
    };
    let claimed = match owner {
        Some(Ok(Owner::Ours)) if !(recorded_ours(baseline, id) && under) => {
            record_ours(baseline, (id, installed_at), at);
            true
        }
        Some(Ok(Owner::Open)) if recorded_ours(baseline, id) || left_open => {
            record_not_ours(baseline, id, at);
            true
        }
        Some(Ok(Owner::Theirs)) if recorded_ours(baseline, id) => {
            record_theirs(baseline, (id, installed_at), at);
            true
        }
        _ => false,
    };
    claimed || elsewhere
}

/// Forget, in the baseline, every record of who holds each service of `installed`, where
/// it is not a rehearsal and the baseline reads.
///
/// # Errors
///
/// Returns the refusal where the baseline could not be written.
pub(crate) fn forgotten(ctx: &Ctx, installed: &Installed) -> Result<(), Box<Problem>> {
    if ctx.dry_run {
        return Ok(());
    }
    let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
    let held = |baseline: &Baseline, id: &str| {
        FIELDS
            .iter()
            .any(|field| baseline.expected(id, field).is_some())
    };
    let services: Vec<&str> = installed
        .services
        .iter()
        .map(|placed| placed.service.as_str())
        .filter(|id| held(&baseline, id))
        .collect();
    if lost || services.is_empty() {
        return Ok(());
    }
    for id in services {
        for field in FIELDS {
            baseline.forget(id, field);
        }
    }
    super::super::written_baseline(ctx, &baseline).map_err(|why| Box::new(why.problem()))
}

/// Forget, in the baseline, every record of who holds a service of `installed` that names no
/// install, but that who does is to be asked again, where it is not a rehearsal and the baseline
/// reads.
///
/// # Errors
///
/// Returns the store's failure where the baseline could not be written.
pub(crate) fn unvouched(
    ctx: &Ctx,
    installed: &Installed,
) -> Result<(), crate::config::store::Failure> {
    if ctx.dry_run {
        return Ok(());
    }
    let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
    let services: Vec<&str> = installed
        .services
        .iter()
        .map(|placed| placed.service.as_str())
        .filter(|id| baseline.expected(id, UNDER).is_none())
        .filter(|id| {
            CERTAIN
                .iter()
                .any(|field| baseline.expected(id, field).is_some())
        })
        .collect();
    if lost || services.is_empty() {
        return Ok(());
    }
    for id in services {
        for field in CERTAIN {
            baseline.forget(id, field);
        }
    }
    super::super::written_baseline(ctx, &baseline)
}

/// What the baseline records of the services of one install.
#[derive(Debug, Default)]
pub(crate) struct Under {
    /// Each lemonfiber holds under it.
    claimed: Vec<String>,
    /// Each open to the household under it.
    open: Vec<String>,
}

/// What the baseline records of the services of `installed` under its install.
pub(crate) fn recorded_under(ctx: &Ctx, installed: &Installed) -> Under {
    let (baseline, _) = super::super::load_baseline(ctx).starting();
    let at = installed.installed_at;
    let each = |recorded: fn(&Baseline, &str, Option<Instant>) -> bool| {
        let services = installed.services.iter();
        services
            .map(|placed| placed.service.clone())
            .filter(|id| recorded(&baseline, id, at))
            .collect()
    };
    Under {
        claimed: each(ours),
        open: each(open),
    }
}

/// Put back, in the baseline, what an update's new version `would` recorded of who holds
/// its services and those of the version it replaced, `was`, where it is not a rehearsal
/// and the baseline reads: each recorded lemonfiber's under `was`'s install `before` the update
/// that is still recorded lemonfiber's is so again under that install, and every other recorded
/// so is to be asked again. A record that one is not lemonfiber's is kept, and one somebody else
/// holds that was open `before` the update is open under `was`'s install again.
pub(crate) fn carried_back(ctx: &Ctx, (would, was): (&Installed, &Installed), before: &Under) {
    if ctx.dry_run {
        return;
    }
    let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
    let mut services: Vec<&str> = [would, was]
        .iter()
        .flat_map(|installed| {
            installed
                .services
                .iter()
                .map(|placed| placed.service.as_str())
        })
        .filter(|id| recorded_ours(&baseline, id))
        .collect();
    services.sort_unstable();
    services.dedup();
    let left: Vec<&String> = before
        .open
        .iter()
        .filter(|id| !recorded_ours(&baseline, id))
        .filter(|id| baseline.expected(id, ELSEWHERE).is_some())
        .collect();
    if lost || (services.is_empty() && left.is_empty()) {
        return;
    }
    let at = ctx.stamp();
    for id in left {
        baseline.record(id, OPEN, TO_THE_HOUSEHOLD, at);
        record_under(&mut baseline, (id, was.installed_at), at);
    }
    for id in services {
        if before.claimed.iter().any(|one| one == id) {
            record_ours(&mut baseline, (id, was.installed_at), at);
        } else {
            record_unknown(&mut baseline, id, at);
        }
    }
    super::super::save_baseline(ctx, &baseline);
}

#[cfg(test)]
mod tests;
