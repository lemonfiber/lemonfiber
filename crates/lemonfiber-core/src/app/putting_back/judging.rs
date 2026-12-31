//! Whether a run of changes can be put back, asked without touching anything.

use crate::error::Problem;
use crate::journal::{Change, Kind};
use crate::rollback::{standing, Reversal as Judgement};

use super::refused::{cannot_succeed, of_its_own};
use super::Noted;
use crate::app::Ctx;

/// Whether `one`, among the changes `later` than `change`, wrote a newer value of the same
/// secret into the same starting file, so putting both back judges the file by `one` alone.
fn written_over(change: &Change, one: &Change, later: &[Change]) -> bool {
    let into = |change: &Change| match &change.kind {
        Kind::Seeded { path, secret, .. } => Some((path.clone(), secret.clone())),
        _ => None,
    };
    into(change).is_some() && into(change) == into(one) && later.contains(one)
}

/// The judgement, made whole before anything is touched.
///
/// Answers with what going back *also* means for the changes it will put back, and
/// refuses at the first change it will not: drift, or a later change that depends on
/// it. One function for [`super::carried_out`] and [`super::admitted`], so the question
/// asked before a caller's own first step and the one asked before the reversal's are the
/// same one.
///
/// # Errors
///
/// Where a change of the run cannot be put back.
pub(super) fn judged(
    ctx: &Ctx,
    changes: &[Change],
    run: &[&Change],
    at: &str,
) -> Result<Vec<Noted>, Box<Problem>> {
    // Read once rather than per change: the drift question asks the same file as many
    // times as there are entries otherwise.
    let holds = crate::settings::holding(ctx);

    // What a file holds, for a region: whether it is still the one that was written.
    let reads = |path: &str| -> Option<String> { lemonfiber_platform::fs::text(path).ok() };

    // Judged whole before anything is touched. The refusal carries the reason the
    // judgement gave and what to do instead, which for a change nothing here can put
    // back is the only useful half of the answer.
    let mut noted: Vec<Noted> = Vec::new();
    for change in run {
        let position = changes
            .iter()
            .position(|held| held == *change)
            .unwrap_or(changes.len());
        let later = changes.get(position + 1..).unwrap_or_default();
        let verdict = Some(change)
            .filter(|change| !run.iter().any(|one| written_over(change, one, later)))
            .and_then(|change| crate::app::recover::unseedable(ctx, changes, change))
            .unwrap_or_else(|| standing(change, later, &holds, &reads));
        if verdict.reversal == Judgement::None {
            // The reason and what to do instead, joined rather than branched on: a
            // refusal carrying no remedy is a shape this judgement does not produce, and
            // a branch for it would be a line no test could ever reach.
            if let Some((code, refusal)) = verdict
                .refusal
                .as_ref()
                .and_then(|refusal| refusal.code.map(|code| (code, refusal)))
            {
                return Err(Box::new(of_its_own(code, at, &change.target, refusal)));
            }
            let why = verdict
                .refusal
                .map(|refusal| {
                    [Some(refusal.because), refusal.instead]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<String>>()
                        .join(" — ")
                })
                .unwrap_or_default();
            return Err(Box::new(cannot_succeed(at, &change.target, &why)));
        }
        // It goes back, and going back is not the whole of what happens. A judgement
        // that says so on a change it can still carry out is saying the one thing an
        // operator would otherwise find out by going to look.
        // Read off the refusal rather than branched on: a partial judgement always says
        // what it leaves, and a branch for one that did not would be a line no test reaches.
        if verdict.reversal == Judgement::Partial {
            noted.extend(verdict.refusal.map(|refusal| {
                Noted {
                    target: change.target.clone(),
                    because: [Some(refusal.because), refusal.instead]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<String>>()
                        .join(" — "),
                }
            }));
        }
    }
    Ok(noted)
}

/// Whether `change` made what one of `run`, in `changes`, made after it: what it made was gone by
/// then, as an install that was itself put back leaves its record, and nothing of it still stands.
pub(super) fn made_again(changes: &[Change], run: &[&Change], change: &Change) -> bool {
    let Kind::Made { path } = &change.kind else {
        return false;
    };
    changes
        .iter()
        .skip_while(|one| *one != change)
        .skip(1)
        .any(|later| {
            run.contains(&later) && matches!(&later.kind, Kind::Made { path: made } if made == path)
        })
}
