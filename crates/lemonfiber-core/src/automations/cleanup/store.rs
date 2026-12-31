//! What library cleanup keeps under lemonfiber's data directory: the ids of the plans drawn
//! and not yet applied, the plan drawn last, what the last apply came to, and the last proof.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::super::Proved;
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::Instant;
use crate::model::{CleanupApplied, CleanupPlan};

/// What cleanup keeps of its plans.
const KEPT: &str = "plans.json";

/// The last proof.
const PROVED: &str = "proved.json";

/// How many plans drawn and not yet applied are kept apart from those never drawn.
const DRAWN_KEPT: usize = 16;

/// What cleanup keeps of its plans.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Kept {
    /// The ids of the plans drawn and not yet applied, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) drawn: Vec<String>,
    /// The plan drawn last, while it is not applied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) plan: Option<CleanupPlan>,
    /// Whether the plan drawn last matched nothing.
    #[serde(default)]
    pub(super) nothing_matches: bool,
    /// Why the last plan asked for was refused, where it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) refused: Option<String>,
    /// What the last apply came to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) applied: Option<CleanupApplied>,
    /// Whether an apply is under way.
    #[serde(default)]
    pub(super) applying: bool,
    /// The plan the operator was last told is ready, drawn because the data location is
    /// nearly full.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) alerted: Option<String>,
}

impl Kept {
    /// Keep `plan` as the plan drawn last, its id among those that may be applied, and no
    /// apply as running: one cut short before it finished never ran on.
    pub(super) fn drew(&mut self, plan: Option<CleanupPlan>) {
        self.refused = None;
        self.applying = false;
        self.nothing_matches = plan.is_none();
        if let Some(drawn) = &plan {
            self.drawn.retain(|id| *id != drawn.id);
            self.drawn.push(drawn.id.clone());
            let over = self.drawn.len().saturating_sub(DRAWN_KEPT);
            self.drawn.drain(..over);
        }
        self.plan = plan;
    }

    /// Whether the plan `id` was drawn and is not yet applied.
    pub(super) fn may_apply(&self, id: &str) -> bool {
        self.drawn.iter().any(|drawn| drawn == id)
    }

    /// Spend the plan `id`: it is never applied again.
    pub(super) fn spend(&mut self, id: &str) {
        self.drawn.retain(|drawn| drawn != id);
        if self.plan.as_ref().is_some_and(|plan| plan.id == id) {
            self.plan = None;
        }
    }
}

/// The file `name` in cleanup's directory, and nothing where the context has no layout.
fn file(ctx: &Ctx, name: &str) -> Option<PathBuf> {
    crate::app::targets::layout(ctx).map(|paths| paths.cleanup().join(name))
}

/// What cleanup keeps of its plans, or why it cannot be read.
pub(super) fn kept(ctx: &Ctx) -> Result<Kept, Box<Problem>> {
    crate::app::record::read(file(ctx, KEPT).as_deref())
}

/// Keep what cleanup keeps of its plans: nothing on a rehearsal.
///
/// # Errors
///
/// Where it cannot be written.
pub(super) fn keep(ctx: &Ctx, kept: &Kept) -> Result<(), Box<Problem>> {
    if ctx.dry_run {
        return Ok(());
    }
    crate::app::record::keep(file(ctx, KEPT).as_deref(), kept)
}

/// Let go of every plan drawn and of what the last apply came to, each of which names what
/// was played, or where a deletion made at `until` is finished only where either is from
/// before it; an apply under way stays one. What cleanup keeps is dropped where it cannot be
/// read, since every plan in it can be drawn again.
///
/// # Errors
///
/// Where what cleanup keeps can neither be read nor dropped, or cannot be written.
pub(crate) fn forget(ctx: &Ctx, until: Option<Instant>) -> Result<(), Box<Problem>> {
    let held = match kept(ctx) {
        Ok(held) => held,
        Err(unread) => {
            let dropped = std::fs::remove_file(file(ctx, KEPT).unwrap_or_default());
            return dropped.map_err(|_| unread);
        }
    };
    let before = |at: Instant| until.is_none_or(|until| at <= until);
    let names = held.plan.as_ref().is_some_and(|plan| before(plan.drawn))
        || held.applied.as_ref().is_some_and(|one| before(one.at));
    if until.is_some() && !names {
        return Ok(());
    }
    let nothing = Kept {
        applying: held.applying,
        ..Kept::default()
    };
    keep(ctx, &nothing)
}

/// Keep that the operator is told the plan `id` is ready, answering whether they were not
/// told of it before and that is now kept.
pub(super) fn first_told(ctx: &Ctx, id: &str) -> bool {
    let Ok(_held) = super::super::playback::holding(ctx) else {
        return false;
    };
    kept(ctx)
        .ok()
        .filter(|kept| kept.alerted.as_deref() != Some(id))
        .is_some_and(|mut kept| {
            kept.alerted = Some(id.to_owned());
            keep(ctx, &kept).is_ok()
        })
}

/// The last proof, where one ran.
pub(super) fn proved(ctx: &Ctx) -> Option<Proved> {
    crate::app::record::kept(file(ctx, PROVED).as_deref())
}

/// Keep the last proof: nothing on a rehearsal.
///
/// # Errors
///
/// Where it cannot be written.
pub(super) fn keep_proved(ctx: &Ctx, proved: &Proved) -> Result<(), Box<Problem>> {
    if ctx.dry_run {
        return Ok(());
    }
    crate::app::record::keep(file(ctx, PROVED).as_deref(), &Some(proved.clone()))
}
