//! Why the files of a service were not carried over, and what to do about it.

use crate::error::Problem;
use crate::model::{Carried, Uncarried};

/// What to do about an engine that did not do its part.
pub(super) const AGAIN: &str = "Check the container engine is running, then ask for the same again";

/// Why the files of a service were not carried over.
pub(super) struct Refusal {
    pub(super) why: String,
    pub(super) remedy: String,
}

impl Refusal {
    /// The refusal over `why`, undone by `remedy`.
    pub(super) fn new(why: impl Into<String>, remedy: impl Into<String>) -> Self {
        Self {
            why: why.into(),
            remedy: remedy.into(),
        }
    }

    /// The refusal over `problem`.
    pub(super) fn over(problem: &Problem) -> Self {
        let remedy = problem.remedies.first();
        Self::new(
            problem
                .detail
                .clone()
                .unwrap_or_else(|| problem.summary.clone()),
            remedy.map_or_else(|| AGAIN.to_owned(), |remedy| remedy.action.clone()),
        )
    }
}

/// `service`, whose files were not carried over for `refusal`.
pub(super) fn not(service: &str, refusal: &Refusal) -> Uncarried {
    Uncarried {
        service: service.to_owned(),
        why: refusal.why.clone(),
        remedy: refusal.remedy.clone(),
    }
}

/// `refused`, with what was copied before it: each copy stays, and is held to its volume again
/// by whatever asks next.
pub(crate) fn after(mut refused: Uncarried, carried: &[Carried]) -> Uncarried {
    let copied = carried
        .iter()
        .map(|one| format!("{}'s files to {}", one.service, one.to));
    let copied: Vec<String> = copied.collect();
    if !copied.is_empty() {
        refused.why = format!(
            "{}. Copied before that, and left there: {}. Their volumes still hold them",
            refused.why,
            copied.join(", ")
        );
    }
    refused
}
