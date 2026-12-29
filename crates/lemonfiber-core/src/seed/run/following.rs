//! The steps that follow an act once it held: what the proxy serves, what the outside watcher
//! covers, what the request gate forwards to and what the dashboard shows, each brought in
//! step with what is installed and settled then, and each named where it did not come through.

use lemonfiber_contract::capabilities::dashboard::show;
use lemonfiber_contract::capabilities::proxy::front;
use lemonfiber_contract::capabilities::status::watch;

use super::{automating, fronting, gate, showing, watching, Ctx};
use crate::app::engine::Containers;
use crate::app::plugins::conformance;
use crate::error::Remedy;
use crate::model::Unsettled;
use crate::seed::State;
use crate::update::run::Moved;

/// Every step that holds the stack to what is installed, whichever plugin the act was on.
const HELD_TO_WHAT_IS_INSTALLED: [&str; 3] =
    [fronting::CONNECTION, watching::CONNECTION, gate::CONNECTION];

/// The command that tries a step again.
const AGAIN: &str = "lemonfiber seed";

/// Hold the proxy's routes, the outside watcher's monitors and the request gate's routes to
/// what is installed now, as installing, updating or removing a plugin owes them: each that
/// did not come through.
pub(crate) async fn reinstalled(ctx: &Ctx) -> Vec<Unsettled> {
    let routes = rerouted(ctx).await;
    let monitors = rewatched(ctx).await;
    let gated = regated(ctx).await;
    routes.into_iter().chain(monitors).chain(gated).collect()
}

/// Hold the request gate to its routes: why it did not come through, where it did not.
async fn regated(ctx: &Ctx) -> Option<Unsettled> {
    let (why, remedy) = gate::regate(ctx).await?.into_iter().find_map(outstanding)?;
    Some(Unsettled {
        step: gate::CONNECTION.to_owned(),
        why,
        remedy,
    })
}

/// Hold the proxy to its routes: why it did not come through, where it did not.
pub(crate) async fn rerouted(ctx: &Ctx) -> Option<Unsettled> {
    let state = fronting::refront(ctx).await;
    followed(
        ctx,
        fronting::CONNECTION,
        state,
        (front::CAPABILITY, front::MAJOR),
    )
    .await
}

/// Hold the outside watcher to its monitors: why it did not come through, where it did not.
pub(crate) async fn rewatched(ctx: &Ctx) -> Option<Unsettled> {
    let state = watching::remonitor(ctx).await;
    followed(
        ctx,
        watching::CONNECTION,
        state,
        (watch::CAPABILITY, watch::MAJOR),
    )
    .await
}

/// Hold the dashboard to what it shows: why it did not come through, where it did not.
pub(crate) async fn reshown(ctx: &Ctx) -> Option<Unsettled> {
    let state = showing::reshow(ctx).await;
    followed(
        ctx,
        showing::CONNECTION,
        state,
        (show::CAPABILITY, show::MAJOR),
    )
    .await
}

/// Hand each cross-seed tool the indexers left after a change of which are left out, and what
/// that left unsettled; nothing where the stack cannot be read.
pub(crate) async fn rehanded(ctx: &Ctx) -> Option<Vec<Unsettled>> {
    let (_, _, fillers) = super::managed(ctx)?;
    Some(unfed(automating::hand_indexers(ctx, &fillers).await))
}

/// Each hand-over of `handed` that did not come through, and each name left out that no
/// indexer carries.
pub(super) fn unfed(handed: Vec<automating::Fed>) -> Vec<Unsettled> {
    let mut unsettled = Vec::new();
    for fed in handed {
        let step = fed.wiring.connection;
        unsettled.extend(fed.unknown.iter().map(|name| Unsettled {
            step: step.clone(),
            why: automating::unnamed(name),
            remedy: Remedy::new("Name it as your indexer manager does, and set it again"),
        }));
        unsettled.extend(
            outstanding(fed.wiring.state).map(|(why, remedy)| Unsettled { step, why, remedy }),
        );
    }
    unsettled
}

/// What an act leaves unsettled that left `earlier` before it `moved` plugins: the last one
/// taken held the stack to what was installed then, so what it left stands in place of what
/// was left of the same steps before it.
pub(crate) fn left<'a>(
    mut earlier: Vec<Unsettled>,
    moved: impl DoubleEndedIterator<Item = &'a Moved>,
) -> Vec<Unsettled> {
    if let Some(last) = moved.rev().find(|one| one.taken) {
        earlier.retain(|one| !HELD_TO_WHAT_IS_INSTALLED.contains(&one.step.as_str()));
        earlier.extend(last.unsettled.iter().cloned());
    }
    earlier
}

/// Say each of `steps`, which an act left that was refused after it changed what is installed:
/// its refusal is its answer, and names none of them.
pub(crate) async fn aloud(ctx: &Ctx, steps: &[Unsettled]) {
    for one in steps {
        let action = &one.remedy.action;
        let command = one.remedy.detail.as_deref().unwrap_or_default();
        ctx.narrator
            .say(&format!(
                "{} did not come through: {}. {action}: {command}",
                one.step, one.why
            ))
            .await;
    }
}

/// Say what each step an act refused after it `moved` plugins still owes, as [`left`] says it.
pub(crate) async fn moved_aloud(ctx: &Ctx, moved: &[Moved]) {
    aloud(ctx, &left(Vec::new(), moved.iter())).await;
}

/// What `step` left, resting in `state`: nothing where it came through, or where nothing that
/// runs fills `capability` at `major`.
async fn followed(
    ctx: &Ctx,
    step: &str,
    state: Option<State>,
    (capability, major): (&str, u32),
) -> Option<Unsettled> {
    let (why, remedy) = match state {
        Some(state) => outstanding(state)?,
        None => unasked(ctx, capability, major).await?,
    };
    Some(Unsettled {
        step: step.to_owned(),
        why,
        remedy,
    })
}

/// Why a step resting in `state` did not come through and what to do about it; nothing where
/// it did.
fn outstanding(state: State) -> Option<(String, Remedy)> {
    let (why, action) = match state {
        State::Skipped { reason } => (reason, "Try it again once it answers"),
        State::Failed { detail: why } | State::Refused { reason: why } => (
            why,
            "Where it says what to do, do that; otherwise try it again",
        ),
        State::Unmatched { reason } => (
            reason,
            "Match its release to the one lemonfiber supports, or update lemonfiber, then try \
             it again",
        ),
        _ => return None,
    };
    Some((why, Remedy::new(action).with_detail(AGAIN)))
}

/// Why what fills `capability` at `major` was not asked while it runs, and what to do about
/// it; nothing where nothing fills it over the contract, or what does is not running.
pub(super) async fn unasked(ctx: &Ctx, capability: &str, major: u32) -> Option<(String, Remedy)> {
    let (_, _, fillers) = super::managed(ctx)?;
    let (filler, _) = fillers.filling(capability)?;
    let running = Containers::read(ctx).await.living().contains(&filler.id);
    if !running || !filler.contracted(capability, major) {
        return None;
    }
    let outside = filler
        .brought_by()
        .filter(|plugin| !conformance::fills(ctx, plugin, capability));
    Some(outside.map_or_else(
        || {
            (
                format!("{} runs and could not be asked", filler.id),
                Remedy::new("Try it again once it answers").with_detail(AGAIN),
            )
        },
        |plugin| {
            (
                format!(
                    "{} runs and is asked nothing, since an answer it gave was outside its \
                     contract",
                    filler.id
                ),
                Remedy::new("Have it proved again, then try this again with lemonfiber seed")
                    .with_detail(format!("lemonfiber plugin prove {plugin}")),
            )
        },
    ))
}

#[cfg(test)]
mod tests;
