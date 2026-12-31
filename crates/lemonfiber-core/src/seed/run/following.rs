//! The steps that follow an act once it held: what the proxy serves, what the outside watcher
//! covers, what the request gate forwards to and what the dashboard shows, each brought in
//! step with what is installed and settled then, and each named where it did not come through.

use lemonfiber_contract::capabilities::dashboard::show;
use lemonfiber_contract::capabilities::proxy::front;
use lemonfiber_contract::capabilities::status::watch;

use super::{fronting, gate, showing, watching, Ctx};
use crate::app::engine::Containers;
use crate::app::plugins::conformance;
use crate::error::{Problem, Remedy};
use crate::model::Unsettled;
use crate::plugin::Installed;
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
/// what is installed now, as installing, updating or removing a plugin, which did `did` to the
/// addresses the proxy serves, owes them.
pub(crate) async fn reinstalled(ctx: &Ctx, did: Addresses) -> Followed {
    let routes = rerouted(ctx, did).await;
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
        why: why.into(),
        remedy,
        kept: false,
    })
}

/// The proxy left as somebody made it, which `why` says, and `kept` where that fails nothing.
fn left_alone(why: String, kept: bool) -> Unsettled {
    Unsettled {
        step: fronting::CONNECTION.to_owned(),
        why: why.into(),
        remedy: Remedy::new("Once its files are set aside, have the routes written again")
            .with_detail(AGAIN),
        kept,
    }
}

/// Each address the proxy may serve still though it ought to be closed, where somebody
/// changed its configuration, for an act that brings none and goes on: nothing written.
pub(crate) async fn still_open(ctx: &Ctx) -> Option<Unsettled> {
    let changed = fronting::found_changed(ctx).await.filter(|one| one.open)?;
    Some(left_alone(changed.said, true))
}

/// What is said by an act that closes an address where none lemonfiber had the proxy serve is
/// on record.
const UNKNOWN: &str = "What lemonfiber last had it serve is on no record, so an address this \
                       closes may answer still.";

/// What an act does to the addresses the proxy serves, where that follows from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Addresses {
    /// It adds or refreshes them: one it leaves open is named and fails nothing.
    Brought,
    /// It takes one away, so it is not done while that one may answer still.
    Closed,
}

impl Addresses {
    /// What taking `going` off the machine does to them: nothing where the household reached
    /// none of its services at one.
    pub(crate) fn gone_with(going: &Installed) -> Self {
        if crate::plugin::household_routes(std::slice::from_ref(going), "").is_empty() {
            Self::Brought
        } else {
            Self::Closed
        }
    }
}

/// Hold the proxy to its routes after an act that did `did` to its addresses: why it did not
/// come through, where it did not. One whose configuration somebody changed is left as they
/// made it, which is said and fails no act but one that closes an address that may be open.
pub(crate) async fn rerouted(ctx: &Ctx, did: Addresses) -> Option<Unsettled> {
    let state = match fronting::refront(ctx).await {
        Some(fronting::Fronted::Changed(changed)) => {
            let kept = did == Addresses::Brought || changed.left == fronting::Left::Wanted;
            let why = if !kept && changed.left == fronting::Left::Unknown {
                format!("{} {UNKNOWN}", changed.said)
            } else {
                changed.said
            };
            return Some(left_alone(why, kept));
        }
        Some(fronting::Fronted::Held(state)) => Some(state),
        None => None,
    };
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
                one.step,
                one.why.why()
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
        why: why.into(),
        remedy,
        kept: false,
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
