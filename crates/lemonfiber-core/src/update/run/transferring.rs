//! What an update would interrupt, and the refusal of one not told what to do about it.

use crate::app::Ctx;
use crate::app::engine::{InFlightReport, Unfinished, Unread, in_flight};
use crate::error::codes::update::STILL_TRANSFERRING;
use crate::error::{Problem, Remedy, State};
use lunarlight_problem::plural::s;

/// The update that waits for the downloads.
pub(super) const WAIT: &str = "lemonfiber update stack --confirm --wait";

/// The update that interrupts them.
pub(super) const INTERRUPT: &str = "lemonfiber update stack --confirm --interrupt";

/// What the download clients are working on, where a run is `stopping` them.
///
/// Asked only when there is a step to take. A stack already on every pin has nothing
/// to warn anybody about, and going to two clients to establish that would be this
/// command making work out of an answer of "nothing".
pub(super) async fn waiting(ctx: &Ctx, stopping: bool) -> InFlightReport {
    if !stopping {
        return InFlightReport::default();
    }
    in_flight(ctx, &[], &[]).await
}

/// What is in flight, as an operator would read it.
pub(super) fn named(active: &[Unfinished]) -> Vec<String> {
    active
        .iter()
        .map(|one| format!("{} ({}%)", one.name, one.progress))
        .collect()
}

/// The refusal for a run that would interrupt what is still coming down and was not told
/// what to do about it.
///
/// Refused rather than reported and carried out. The wait is the offer, and an
/// offer nothing stops the run from walking past is not one — a torrent at ninety-four
/// per cent does not resume where it left off on every tracker, and the operator who
/// would mind is the one who cannot see this list from the command they typed.
pub(super) fn still_transferring(read: &InFlightReport) -> Problem {
    let count = read.downloads.len();
    let silent = Unread::said(&read.unread);
    let said = match (count, &silent) {
        (0, Some(silent)) => silent.trim_end_matches('.').to_owned(),
        _ => format!("{count} download{} still coming down", s(count)),
    };
    let mut detail = named(&read.downloads);
    detail.extend(silent.filter(|_| count > 0));
    let refused = Problem::new(
        STILL_TRANSFERRING,
        said,
        "Updating stops the download clients, and what is part-way down does not always resume \
         where it left off. Nothing has been pulled, stopped or changed.",
        Remedy::new("Let them finish first, then update").with_detail(WAIT),
    )
    .or_try(Remedy::new("Or interrupt them and update now").with_detail(INTERRUPT))
    .in_state(State::Guided);
    if detail.is_empty() {
        refused
    } else {
        refused.with_detail(detail.join("\n"))
    }
}
