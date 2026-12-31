//! The steps that follow an act once it held: what the proxy serves, what the outside watcher
//! covers, what the request gate forwards to and what the dashboard shows, each brought in
//! step with what is installed and settled then, and each named where it did not come through.

use lemonfiber_contract::capabilities::dashboard::show;
use lemonfiber_contract::capabilities::proxy::front;
use lemonfiber_contract::capabilities::status::watch;
use lemonfiber_contract::capabilities::stream::guard;

use super::{enveloping, fronting, gate, showing, watching, Ctx};
use crate::app::engine::Containers;
use crate::app::keeping_out::made;
use crate::app::plugins::conformance;
use crate::error::{Problem, Remedy};
use crate::model::Unsettled;
use crate::seed::State;
use crate::update::run::Moved;

/// Every step that holds the stack to what is installed, whichever plugin the act was on.
const HELD_TO_WHAT_IS_INSTALLED: [&str; 3] =
    [fronting::CONNECTION, watching::CONNECTION, gate::CONNECTION];

/// The command that tries a step again.
const AGAIN: &str = "lemonfiber seed";

/// What the steps after an act came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Followed {
    /// Each step that did not come through.
    pub(crate) unsettled: Vec<Unsettled>,
    /// What is said of each monitor the outside watcher lost, its history with it, or kept.
    pub(crate) watched: Option<String>,
}

impl From<Followed> for crate::plugin::Installs {
    fn from(followed: Followed) -> Self {
        Self {
            unsettled: followed.unsettled,
            watched: followed.watched,
            ..Self::default()
        }
    }
}

/// Hold the proxy's routes, the outside watcher's monitors and the request gate's routes to
/// what is installed now, as installing, updating or removing a plugin owes them.
pub(crate) async fn reinstalled(ctx: &Ctx) -> Followed {
    let routes = rerouted(ctx).await;
    let (monitors, watched) = rewatched(ctx).await;
    let gated = regated(ctx).await;
    Followed {
        unsettled: routes.into_iter().chain(monitors).chain(gated).collect(),
        watched,
    }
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

/// Hold the outside watcher to its monitors: why it did not come through, where it did not,
/// and what is said of each monitor it lost or kept back.
pub(crate) async fn rewatched(ctx: &Ctx) -> (Option<Unsettled>, Option<String>) {
    let (state, watched) = watching::remonitor(ctx).await.unzip();
    let asked = (watch::CAPABILITY, watch::MAJOR);
    let unsettled = followed(ctx, watching::CONNECTION, state, asked).await;
    (unsettled, watched.flatten())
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

/// The stream guard in force, by its id, where one is.
pub(crate) fn guard_in_force(ctx: &Ctx) -> Option<String> {
    let (_, _, fillers) = super::managed(ctx)?;
    let (guarding, _) = fillers.filling(guard::CAPABILITY)?;
    Some(guarding.id.clone())
}

/// Hand the stream guard in force what it enforces, where an act moved it from `before`: why
/// it did not come through, where it did not. A guard goes on enforcing what it was last
/// handed, which nobody kept up while another was in force.
pub(crate) async fn guarded_anew(ctx: &Ctx, before: Option<&str>) -> Option<Unsettled> {
    if guard_in_force(ctx).as_deref() == before {
        return None;
    }
    let until = ctx.seams.clock.now() + ctx.patience;
    unhanded(Box::pin(enveloping::guarding_in_force(ctx, until)).await?)
}

/// Hand the stream guard in force what it enforces, where a restore put something back since
/// it last was: why it did not come through, where it did not. A guard that does not run lets
/// nobody in and is handed it by the start that starts it. A media server that came up with
/// it is given the time a start gives a service to list its keys.
pub(crate) async fn guarded_after_a_restore(ctx: &Ctx) -> Option<Unsettled> {
    if ctx.dry_run || !made::kept(ctx).owed {
        return None;
    }
    if let Some(guard) = guard_in_force(ctx) {
        if !Containers::read(ctx).await.living().contains(&guard) {
            return None;
        }
    }
    let until = ctx.seams.clock.now() + ctx.patience;
    loop {
        let Some(state) = Box::pin(enveloping::guarding_in_force(ctx, until)).await else {
            made::handed(ctx);
            return None;
        };
        if !enveloping::unlisted(&state) || ctx.seams.clock.now() >= until {
            return unhanded(state);
        }
        tokio::time::sleep(enveloping::POLL).await;
    }
}

/// Hand the stream guard among `installed`'s services what it enforces, asked again until
/// `until`: why it did not come through, where it did not.
pub(crate) async fn unguarded(
    ctx: &Ctx,
    installed: &crate::plugin::Installed,
    until: std::time::SystemTime,
) -> Option<Unsettled> {
    unhanded(Box::pin(enveloping::guarding_installed(ctx, installed, until)).await?)
}

/// Why the guard was not handed what it enforces, which came to `state`; nothing where it was.
fn unhanded(state: State) -> Option<Unsettled> {
    let (why, remedy) = outstanding(state)?;
    Some(Unsettled {
        step: enveloping::ENVELOPE.to_owned(),
        why,
        remedy,
    })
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

/// What the outside watcher lost in an act that lost `earlier` before it `moved` plugins,
/// each act's own said in turn.
pub(crate) fn lost<'a>(
    earlier: Option<String>,
    moved: impl Iterator<Item = &'a Moved>,
) -> Option<String> {
    moved.fold(earlier, |said, one| {
        watching::joined(said, one.watched.clone())
    })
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

/// `outcome`, with what the outside watcher lost before it said aloud where it is a refusal,
/// which names none of it.
///
/// # Errors
///
/// The refusal `outcome` is.
pub(crate) async fn or_aloud<T>(
    ctx: &Ctx,
    outcome: Result<T, Box<Problem>>,
    watched: Option<&str>,
) -> Result<T, Box<Problem>> {
    if outcome.is_err() {
        lost_aloud(ctx, watched).await;
    }
    outcome
}

/// Say `watched`, what the outside watcher lost to one part of a larger act, as it happens.
pub(crate) async fn lost_aloud(ctx: &Ctx, watched: Option<&str>) {
    if let Some(said) = watched {
        ctx.narrator.say(said).await;
    }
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
