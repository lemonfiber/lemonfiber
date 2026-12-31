//! What a reversal left standing, each with why.

use super::super::recover::Carried;
use super::{Left, STILL_HOLDING};

/// What a reversal left standing, as the report says it.
///
/// Six lists and five reasons, walked as one: a change only a service can undo where
/// that service did not answer, a setting somebody has chosen since, a sealed record that
/// would not open, a directory still holding something this run did not put there, and a
/// secret whose earlier value was not kept. The second and third cannot arise on this
/// path for an environment setting — the judgement above refuses a run holding either
/// before anything is touched — but they are carried rather than dropped, because the
/// executor can still meet one and a report that silently lost it would be the thing this
/// field exists to prevent.
///
/// A directory still holding something is what a plugin removal meets in the ordinary
/// course of things: two plugins keep their documents in one directory, the first of
/// them made it, and the first to leave finds the second's still inside.
pub(super) fn standing_after(unreached: &[String], carried: &Carried) -> Vec<Left> {
    [
        (unreached, "the service that made it did not answer"),
        (
            carried.beyond_reach.as_slice(),
            "the service that made it did not answer",
        ),
        (
            carried.theirs.as_slice(),
            "it holds something chosen since, which putting this back would discard",
        ),
        (
            carried.unread.as_slice(),
            "the record of what it held is sealed under a key this machine no longer has",
        ),
        (carried.still_holding.as_slice(), STILL_HOLDING),
        (
            carried.to_replace.as_slice(),
            "it is a secret that must be replaced at the terminal: it holds something other \
             than the change left, or its earlier value is not kept",
        ),
    ]
    .into_iter()
    .flat_map(|(targets, because)| {
        targets.iter().map(move |target| Left {
            target: target.clone(),
            because: because.to_owned(),
        })
    })
    .collect()
}
