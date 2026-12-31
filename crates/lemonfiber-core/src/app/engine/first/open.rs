//! A part that runs with nobody holding it: one that waits for the code it is claimed with, and
//! one a claim left open.

use super::{judged, owning, stop_again, unknown, withheld, Containers};
use crate::app::Ctx;
use crate::model::{FirstStart, Unstopped};
use crate::seed::{State, Wiring};

/// Each service held back until the code its part is claimed with is entered that `before`, or
/// the engine now, may hold running all the same: judged with what a start addressed, so none
/// runs on unclaimed.
pub(super) fn uncoded(ctx: &Ctx, before: &Containers) -> Vec<String> {
    crate::settings::run::uncoded(ctx)
        .into_iter()
        .filter(|service| !before.installed(service) && (before.unread() || before.live(service)))
        .collect()
}

/// Each part that runs while the code its claim takes is still waited for, judged as a start
/// judges one it addressed: claimed, where the operator enters the code or its adapter says
/// somebody holds it, or stopped again; how each stands.
pub(crate) async fn uncoded_judged(ctx: &Ctx) -> Vec<Wiring> {
    let now = Containers::read(ctx).await;
    let running = uncoded(ctx, &now);
    if ctx.dry_run || running.is_empty() {
        return Vec::new();
    }
    let (first, _) = Box::pin(judged(ctx, &now, (&running, &[]))).await;
    let unstopped = first.unstopped;
    let unclaimed = first.unclaimed.into_iter().map(|one| {
        let left = unstopped.iter().find(|left| left.service == one.service);
        let detail = left.map_or_else(
            || format!("{}, so lemonfiber stopped it again", one.why),
            |left| {
                format!(
                    "{}, and stopping it again failed: {}",
                    one.why, left.because
                )
            },
        );
        Wiring::settled(format!("{} claimed", one.service), State::Failed { detail })
    });
    first.claimed.into_iter().chain(unclaimed).collect()
}

/// Why `part`, held by neither lemonfiber nor somebody else, as `because` says, was stopped
/// again with each service started with it, and that the stop failed where it did; and
/// each service that stop left running, with why.
pub(crate) async fn stopped_open(ctx: &Ctx, part: &str, because: &str) -> (String, Vec<Unstopped>) {
    let held = withheld::held(ctx);
    let because = withheld::text(held.as_deref(), because);
    let why = format!("nothing says lemonfiber or somebody else holds {part}: {because}");
    let mut first = FirstStart::default();
    stop_again(ctx, &mut first, unknown(&[part.to_owned()], &why)).await;
    let left: Vec<Unstopped> = first
        .unstopped
        .into_iter()
        .map(|one| Unstopped {
            because: withheld::text(held.as_deref(), &one.because),
            ..one
        })
        .collect();
    let failed = left
        .iter()
        .map(|one| format!(", which failed: {}", one.because))
        .collect::<Vec<_>>()
        .concat();
    let next = if owning::to_ask(ctx, part) {
        "; it was held before, so the next start of a form that holds it asks again".to_owned()
    } else {
        owning::unread_record(ctx).map_or_else(String::new, |unread| format!("; {unread}"))
    };
    (
        format!("{why}, so lemonfiber stops it again{failed}{next}"),
        left,
    )
}
