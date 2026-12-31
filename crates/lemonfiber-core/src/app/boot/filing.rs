//! What a boot that did not bring the stack back is filed as: the one condition it raises, with
//! what it costs and how it is put right.

use super::{kept, CHECK, KIND};
use crate::app::Ctx;
use crate::condition::Fault;
use crate::error::codes::life::NO_DATA_LOCATION;
use crate::error::{Problem, Remedy, Severity};
use crate::model::{BootOutcome, BootTunnel};

/// `problem`, once it is raised and kept as what this boot came to.
pub(super) async fn failed(ctx: &Ctx, problem: Box<Problem>) -> Box<Problem> {
    told(ctx, &problem);
    let said = Some(problem.summary.as_str());
    kept::verified(ctx, BootOutcome::Failed, None, BootTunnel::NotChecked, said).await;
    problem
}

/// Raise `problem` as why this boot did not bring the stack back: one of the data drive with its
/// own cost and its own ways out.
pub(super) fn told(ctx: &Ctx, problem: &Problem) {
    if problem.code == NO_DATA_LOCATION {
        raising(ctx, &problem.summary, &problem.meaning, &problem.remedies);
    } else {
        raised(ctx, &problem.summary, NOTHING_CAME_BACK);
    }
}

/// Record that this boot did not come back, with the reason and what it costs.
///
/// The cost is passed in rather than fixed here: a stack that never started and one
/// that started without a proven tunnel are the same check and not the same loss,
/// and one sentence covering both would be true of neither.
pub(super) fn raised(ctx: &Ctx, said: &str, means: &str) {
    let back = Remedy::new("Bring it back").with_detail("lemonfiber up");
    raising(ctx, said, means, &[back]);
}

/// [`raised`], with `ways` out of its own.
fn raising(ctx: &Ctx, said: &str, means: &str, ways: &[Remedy]) {
    let doctor = Remedy::new("See what stopped it").with_detail("lemonfiber doctor");
    let first = ways.first().unwrap_or(&doctor).clone();
    let rest = ways.iter().skip(1).cloned().chain([doctor.clone()]);
    let fault = Fault::new(KIND, Severity::Warning, said, means, first);
    observed(ctx, Some(&rest.fold(fault, Fault::or_else)));
}

/// What a machine that restarted without its stack costs the operator.
pub(super) const NOTHING_CAME_BACK: &str =
    "nothing has been running since this machine started — no downloads, no imports, and \
     nothing to watch";

/// What a stack that came back without a proven tunnel costs.
pub(super) const TUNNEL_UNPROVEN: &str =
    "the stack is back but its tunnel is not established, so the download client's traffic \
     cannot be assumed to be protected";

/// Put what this boot came to into the store the next interaction reads.
///
/// The store keeps `since` untouched while a fault stays raised and counts a
/// recurrence only when one returns, so a machine that has failed to come back nine
/// times running holds one condition rather than nine — which is the whole of what
/// "report a recurring condition once" needs, and the reason this writes a condition
/// rather than a line somewhere.
pub(super) fn observed(ctx: &Ctx, fault: Option<&Fault>) {
    if ctx.dry_run {
        return;
    }
    let mut conditions = crate::app::conditions::load(ctx);
    conditions.observe(CHECK, fault, ctx.stamp());
    crate::app::conditions::save(ctx, &conditions);
}

/// A report for a run that started nothing, and the reason it did not.
pub(crate) fn nothing_started(reason: &str) -> LifecycleReport {
    LifecycleReport {
        action: BOOT.to_owned(),
        plan: Plan {
            forms: Vec::new(),
            profiles: BTreeSet::new(),
            services: Vec::new(),
            dropped: Vec::new(),
            filtered: Vec::new(),
            footprint: crate::stack::closure::Footprint::default(),
            running: crate::stack::closure::Running::Unasked,
            vanished: Vec::new(),
            installing: Vec::new(),
            restarts: Vec::new(),
            offer: None,
        },
        command: Vec::new(),
        rehearsed: false,
        status: None,
        compose_said: None,
        services: Vec::new(),
        condition: None,
        stack_edits: Vec::new(),
        port_conflicts: Vec::new(),
        forwarding: None,
        forwarded: None,
        secured: None,
        watched: None,
        switched: None,
        held: Some(reason.to_owned()),
        offer: None,
        unvetted: None,
        moves: Vec::new(),
        guards: Vec::new(),
        installing: Vec::new(),
        restarts: Vec::new(),
        swept: Vec::new(),
        networks_created: Vec::new(),
        networks_recreated: Vec::new(),
        created_again: Vec::new(),
        passing: None,
        unwatched: None,
        left_over: Vec::new(),
        still_going: Vec::new(),
        unsettled: Vec::new(),
        fencing: None,
        unfenced: Vec::new(),
        narrowed: None,
        outside_fence: Vec::new(),
        unegressed: Vec::new(),
        waiting: Vec::new(),
        rendering: None,
        unrendered: Vec::new(),
        first: crate::model::FirstStart::default(),
    }
}
