//! Library cleanup: the core chooses what the household has finished with from its own record
//! of playback and the request service, answers a plan before anything goes, applies only the
//! plan the operator confirmed and only where it still stands, journals each file before a
//! curator deletes it, and proves that it can do all of it.

use lemonfiber_contract::capabilities::library::curate;

use super::playback::SESSIONS;
use super::{kept, Came, Proved};
use crate::app::{Ctx, Outcome};
use crate::error::codes::cleanup::{HELD, NO_SUCH_PLAN, NO_WATCH_DATA, PLAN_CHANGED};
use crate::error::Problem;
use crate::model::{CleanupPlan, CleanupReport, CleanupState, CleanupTitle, ProofState};
use crate::wiring::Fillers;

mod applying;
mod asking;
mod choosing;
mod gathering;
mod pressing;
mod store;
#[cfg(test)]
mod tests;

/// What the proof runs against.
const AGAINST: &str =
    "the record of playback, the media server, the request service and the curators";

/// What a refusal names as asked.
const AUTOMATION: &str = "library cleanup";

/// What cleanup needs filled to run.
fn runs_on() -> String {
    format!(
        "{} at minor {} and library.curate for video",
        SESSIONS.capability,
        SESSIONS.since().unwrap_or_default()
    )
}

/// What a cleanup command asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CleanupAction {
    /// Show where cleanup stands, the plan last drawn and what the last apply came to.
    Show,
    /// Draw a plan; on a rehearsal, answer it without keeping it.
    Plan,
    /// Apply the plan drawn as `id`, drawing it again first; on a rehearsal, remove nothing.
    Apply {
        /// The plan's id, as drawing it answered.
        id: String,
    },
    /// Prove cleanup: the record of playback, the media server, the request service and
    /// every curator read.
    Prove,
}

/// Which plan a cleanup command answers.
enum Answered {
    /// Nothing: the stack does not run cleanup.
    Unrun,
    /// The plan kept as drawn last.
    Kept,
    /// The plan the command drew, or none where nothing matched.
    Drawn(Option<CleanupPlan>),
}

pub(crate) use gathering::unplaceable_until;
pub(crate) use pressing::pressed;
pub(crate) use store::forget as forgotten;

/// Whether this stack runs library cleanup.
pub(crate) fn runs(fillers: &Fillers) -> bool {
    gathering::runs(fillers)
}

/// The proof of library cleanup, as the last proof left it.
pub(crate) fn proof(ctx: &Ctx) -> crate::model::Proof {
    kept::proof(store::proved(ctx).as_ref(), AGAINST)
}

/// Answer a cleanup command.
///
/// # Errors
///
/// Where the stack does not run cleanup, a plan cannot be drawn from what the household
/// watched and asked, the plan asked to be applied is not one waiting, has changed or
/// cleanup is held, or what cleanup keeps cannot be read or written.
pub(crate) async fn answered(ctx: &Ctx, action: CleanupAction) -> Result<Outcome, Box<Problem>> {
    let running = crate::seed::run::settled_fillers(ctx).filter(runs);
    let Some(fillers) = running.as_ref() else {
        return match action {
            CleanupAction::Show => report(ctx, Answered::Unrun),
            _ => Err(super::not_run(AUTOMATION, &runs_on())),
        }
        .map(|report| Outcome::Cleanup(Box::new(report)));
    };
    let drawn = match action {
        CleanupAction::Show => Answered::Kept,
        CleanupAction::Plan => Answered::Drawn(planned(ctx, fillers).await?),
        CleanupAction::Apply { id } => match applying::applied(ctx, fillers, &id).await? {
            Some(rehearsed) => Answered::Drawn(Some(rehearsed)),
            None => Answered::Kept,
        },
        CleanupAction::Prove => {
            let proof = Proved {
                checked: ctx.stamp().seconds(),
                came_to: proved(ctx, fillers).await,
            };
            store::keep_proved(ctx, &proof)?;
            Answered::Kept
        }
    };
    report(ctx, drawn).map(|report| Outcome::Cleanup(Box::new(report)))
}

/// Draw a plan now and keep it as the plan drawn last, answering it, or nothing where
/// nothing matches.
///
/// # Errors
///
/// Where what the household watched and asked cannot be read, or what cleanup keeps cannot
/// be read or written.
async fn planned(ctx: &Ctx, fillers: &Fillers) -> Result<Option<CleanupPlan>, Box<Problem>> {
    let drawn = drawn(ctx, fillers).await;
    let _held = super::playback::holding(ctx)?;
    let mut kept = store::kept(ctx)?;
    match drawn.and_then(|drawn| drawn.standing(ctx)) {
        Ok(plan) => {
            kept.drew(plan.clone());
            store::keep(ctx, &kept)?;
            Ok(plan)
        }
        Err(gap) => {
            kept.refused = Some(gap.why.clone());
            store::keep(ctx, &kept)?;
            Err(super::refused(NO_WATCH_DATA, AUTOMATION, gap.why))
        }
    }
}

/// Why nothing can be proposed where the record may be missing plays and holds none.
const NO_PLAY_KEPT: &str = "the record holds no play it can place on a title";

/// What a plan was drawn as, and how many times the history it was drawn from had been
/// deleted.
struct Drawn {
    /// The plan, or nothing where nothing matches.
    plan: Option<CleanupPlan>,
    /// How many times the history had been deleted.
    deletions: u64,
}

impl Drawn {
    /// The plan, where the history it was drawn from was not deleted since.
    ///
    /// # Errors
    ///
    /// Where it was.
    fn standing(self, ctx: &Ctx) -> Result<Option<CleanupPlan>, gathering::Gap> {
        if super::playback::deletions(ctx) == Some(self.deletions) {
            Ok(self.plan)
        } else {
            Err(gathering::Gap::short(DELETED_MEANWHILE.to_owned()))
        }
    }
}

/// A plan drawn now from what the household watched and asked.
async fn drawn(ctx: &Ctx, fillers: &Fillers) -> Result<Drawn, gathering::Gap> {
    let read = gathering::read(ctx, fillers).await?;
    drawn_from(ctx, &read).await
}

/// A plan drawn now from what was `read`, borne out by the media server where the record may
/// be missing a play.
async fn drawn_from(ctx: &Ctx, read: &gathering::Read) -> Result<Drawn, gathering::Gap> {
    let titles = choosing::chosen(
        &choosing::Weighed {
            now: ctx.stamp(),
            idle: u64::from(crate::settings::cleanup_idle_days(ctx)) * crate::instant::DAY,
            played: &read.played,
            unplaced: &read.unplaced,
            asked: &read.asked,
        },
        &read.held,
    );
    let stood = match &read.doubt {
        Some(doubt) if read.played.is_empty() => {
            return Err(gathering::Gap::short(doubt.said(NO_PLAY_KEPT)));
        }
        Some(doubt) => asking::borne_out(ctx, read, doubt, titles).await?,
        None => asking::Stood {
            titles,
            held_back: Vec::new(),
            limit: None,
        },
    };
    Ok(Drawn {
        plan: (!stood.titles.is_empty()).then(|| plan_of(ctx, stood)),
        deletions: read.deletions,
    })
}

/// The plan of what `stood`, drawn now.
fn plan_of(ctx: &Ctx, stood: asking::Stood) -> CleanupPlan {
    let asking::Stood {
        titles,
        held_back,
        limit,
    } = stood;
    CleanupPlan {
        id: identified(&titles),
        drawn: ctx.stamp(),
        reclaims: titles
            .iter()
            .flat_map(|title| &title.candidates)
            .map(|candidate| candidate.file.size)
            .sum(),
        titles,
        held_back,
        limit,
    }
}

/// The id of a plan of `titles`: the SHA-256 of its candidates with each one's files,
/// sizes and evidence.
fn identified(titles: &[CleanupTitle]) -> String {
    crate::ports::digest::sha256(&serde_json::to_string(titles).unwrap_or_default())
}

/// What proving cleanup comes to now.
async fn proved(ctx: &Ctx, fillers: &Fillers) -> Came {
    match gathering::read(ctx, fillers).await {
        Err(gap) => short_of(gap),
        Ok(read) => {
            let short = read.curators.iter().find(|gap| !gap.unasked);
            match short.or_else(|| read.curators.first()) {
                None => drawn_from(ctx, &read)
                    .await
                    .map_or_else(short_of, |_| Came::Working),
                Some(gap) => short_of(gap.clone()),
            }
        }
    }
}

/// What a proof that fell short by `gap` comes to.
fn short_of(gap: gathering::Gap) -> Came {
    if gap.unasked {
        Came::Unknown { why: gap.why }
    } else {
        Came::Unproven { why: gap.why }
    }
}

/// Cleanup as it stands, answering `drawn` as the plan where a command drew one.
///
/// # Errors
///
/// Where what cleanup keeps cannot be read.
fn report(ctx: &Ctx, drawn: Answered) -> Result<CleanupReport, Box<Problem>> {
    let kept = store::kept(ctx)?;
    let proof = proof(ctx);
    let unrun = matches!(drawn, Answered::Unrun);
    let (plan, nothing_matches) = match drawn {
        Answered::Drawn(plan) => {
            let none = plan.is_none();
            (plan, none)
        }
        Answered::Kept | Answered::Unrun => (kept.plan.clone(), kept.nothing_matches),
    };
    let state = if unrun {
        CleanupState::Unconfigured
    } else if crate::settings::cleanup_held(ctx) {
        CleanupState::Held
    } else if kept.applying {
        CleanupState::Cleaning
    } else if kept.refused.is_some() || proof.state == ProofState::Unknown {
        CleanupState::Degraded
    } else if ctx.dry_run && plan.is_some() {
        CleanupState::DryRun
    } else if plan.is_some() {
        CleanupState::AwaitingConfirmation
    } else {
        CleanupState::Idle
    };
    Ok(CleanupReport {
        state,
        proof,
        idle_days: crate::settings::cleanup_idle_days(ctx),
        refused: kept.refused,
        plan,
        nothing_matches,
        applied: kept.applied,
        rehearsed: ctx.dry_run,
    })
}

/// Why no plan is drawn from a history deleted while it was read.
const DELETED_MEANWHILE: &str = "the viewing history was deleted while the plan was drawn";

/// The refusal of an apply while cleanup is held.
fn held() -> Box<Problem> {
    super::refused(
        HELD,
        AUTOMATION,
        "LEMONFIBER_CLEANUP is held, so no plan is applied".to_owned(),
    )
}

/// The refusal of an apply of `id`, which is not a plan waiting.
fn no_such_plan(id: &str) -> Box<Problem> {
    super::refused(
        NO_SUCH_PLAN,
        AUTOMATION,
        format!("no plan {id} is waiting: it was never drawn, or it was applied already"),
    )
}

/// The refusal of an apply of `id`, which no longer stands, naming the plan `now` that does.
fn changed(id: &str, now: Option<&CleanupPlan>) -> Box<Problem> {
    let stands = now.map_or_else(
        || "nothing matches now".to_owned(),
        |plan| format!("the plan as it stands now is {}", plan.id),
    );
    super::refused(
        PLAN_CHANGED,
        AUTOMATION,
        format!(
            "plan {id} differs from what the library holds now, so nothing was removed; {stands}"
        ),
    )
}

/// The curator filing `id`, asked over `library.curate`.
async fn curator(
    ctx: &Ctx,
    fillers: &Fillers,
    id: &str,
) -> Option<std::sync::Arc<dyn curate::Fills>> {
    crate::app::targets::target_named(ctx, fillers, id)
        .await
        .and_then(|target| target.asked)
}
