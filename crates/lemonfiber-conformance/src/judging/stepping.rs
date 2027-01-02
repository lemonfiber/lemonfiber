//! What each step's recording shows, and what a later case has to show for it.

use super::{Judged, Owed, Read, Stated, faulted};
use crate::recording;

/// Why a step answered with a refusal is refused, where its operation is offered.
pub(super) const NOT_DONE: &str = "refused what the case has it do, which only an answer shows";

/// The statuses an operation that was done is answered with.
const SUCCEEDED: std::ops::Range<u16> = 200..300;

/// What the recording of a step shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Shown {
    /// Nothing: it is no step, its operation is not offered, or nothing was read.
    Nothing,
    /// That it was refused, its operation being offered.
    Refused,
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
        if !SUCCEEDED.contains(&response.status) {
            return Self::Refused;
        }
        let held = response.json.as_ref().zip(one.case.shows);
        Self::Done {
            stands: held.and_then(|(json, shows)| json.pointer(shows.pointer).cloned()),
        }
    }
}

/// What a case comes to for a step that was not done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Undone {
    /// Nothing: it is no step that was refused.
    Nothing,
    /// It had to be done.
    Due,
    /// There was nothing to do it to: the step it builds on is not offered in its case, and the
    /// manifest says so.
    Baseless {
        /// Why no recording shows that step, as the manifest says.
        why: String,
    },
}

impl Undone {
    /// What `judged`, which its recording alone came to, comes to with this.
    pub(super) fn of(self, judged: Judged) -> Judged {
        match self {
            Self::Nothing => judged,
            Self::Due => Judged {
                verdict: faulted(judged.verdict, NOT_DONE),
                ..judged
            },
            Self::Baseless { why } => Judged {
                unshown: Some(why),
                ..judged
            },
        }
    }
}

/// What each case of `owed` comes to for not being done, its recording being the one in `read`.
pub(super) fn undone_steps(owed: &[Owed<'_>], read: &[Read]) -> Vec<Undone> {
    let of = |(at, one): (usize, &Read)| {
        if one.shown != Shown::Refused {
            return Undone::Nothing;
        }
        let ground = built_on(owed, at).and_then(|at| owed.get(at).zip(read.get(at)));
        match ground.map(|(ground, read)| (&ground.stated, read.answers)) {
            Some((Stated::Unshown { why }, Some(false))) => Undone::Baseless { why: why.clone() },
            _ => Undone::Due,
        }
    };
    read.iter().enumerate().map(of).collect()
}

/// The place in `owed` of the step the one at `at` builds on: the one whose doing the nearest
/// step before it looks for in its answer. None builds on nothing, and neither does one that
/// looks for something itself, since asking how things stand needs nothing done before.
fn built_on(owed: &[Owed<'_>], at: usize) -> Option<usize> {
    let one = owed.get(at).filter(|one| one.case.shows.is_none())?;
    let is_beside = |other: &Owed<'_>| {
        other.case.step && other.service == one.service && other.contract == one.contract
    };
    let looked_for = owed
        .iter()
        .take(at)
        .rev()
        .filter(|other| is_beside(other))
        .find_map(|other| other.case.shows)?
        .once;
    owed.iter()
        .position(|other| is_beside(other) && other.case.case == looked_for)
}

/// Each case of `owed` that looks for something its answer in `came` does not hold, by its
/// place, with why, where the earlier step bringing it about was done.
pub(super) fn unshown_by_steps(owed: &[Owed<'_>], came: &[Shown]) -> Vec<(usize, String)> {
    let done = |one: &Owed<'_>, case: &str| {
        owed.iter().zip(came).any(|(other, came)| {
            matches!(came, Shown::Done { .. })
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
