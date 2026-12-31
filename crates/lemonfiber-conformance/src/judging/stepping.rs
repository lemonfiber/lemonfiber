//! What each step's recording shows, and what a later case has to show for it.

use super::Owed;
use crate::recording;

/// What the recording of a step shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Shown {
    /// Nothing: it is no step, its operation is not offered, or nothing was read.
    Nothing,
    /// That it was done, and what stands where its case looks, where it looks anywhere.
    Done {
        /// What stands there.
        stands: Option<serde_json::Value>,
    },
}

impl Shown {
    /// What `response` shows of the case `one` owes, where it `answers` its operation.
    pub(super) fn of(one: &Owed<'_>, response: &recording::Answer, answers: bool) -> Self {
        if !(one.case.step && answers) {
            return Self::Nothing;
        }
        let held = response.json.as_ref().zip(one.case.shows);
        Self::Done {
            stands: held.and_then(|(json, shows)| json.pointer(shows.pointer).cloned()),
        }
    }
}

/// Each case of `owed` that looks for something its answer in `came` does not hold, by its
/// place, with why, where the earlier step bringing it about was done.
pub(super) fn unshown_by_steps(owed: &[Owed<'_>], came: &[Shown]) -> Vec<(usize, String)> {
    let done = |one: &Owed<'_>, case: &str| {
        owed.iter().zip(came).any(|(other, came)| {
            *came != Shown::Nothing
                && other.service == one.service
                && other.contract == one.contract
                && other.case.case == case
        })
    };
    owed.iter()
        .zip(came)
        .enumerate()
        .filter_map(|(at, (one, came))| {
            let shows = one.case.shows?;
            let Shown::Done { stands } = came else {
                return None;
            };
            (stands.as_ref() != Some(&shows.value) && done(one, shows.once)).then(|| {
                let stands = stands.clone().unwrap_or_default();
                (
                    at,
                    format!(
                        "answered {stands} at {}, and it is {} once {} was answered",
                        shows.pointer, shows.value, shows.once
                    ),
                )
            })
        })
        .collect()
}
