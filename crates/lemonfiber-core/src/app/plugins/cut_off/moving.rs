//! An install that was cut off while it moved in place of the stack's own service: which of the
//! two containers stands under that id now, by the ids of those that stood there before it
//! began, and what becomes of each.

use std::collections::BTreeSet;

use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};

use super::command;
use crate::app::engine::first::asked_alone;
use crate::app::plugins::reversing::{files_back, uninstalled};
use crate::app::putting_back::Reversal;
use crate::app::Ctx;
use crate::docker::Halted;
use crate::plugin::Installed;
use crate::ports::docker::{Container, Lifecycle};
use crate::seed::{State, Wiring};
use crate::settings::before::{self, Begun, Stood};

/// What a move that was cut off came to.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Met {
    /// It was no move, or nothing says what stood there before it.
    Plain,
    /// The container from before it stands and runs as it did, or the move was put back whole:
    /// said by [`told`].
    Back,
    /// The new one started over the data of the one before, or nothing tells which of the two
    /// stands.
    Waits,
}

/// Which of the two stands.
#[derive(Debug, PartialEq, Eq)]
enum Stands {
    /// Each container from before, and no new one that ever started.
    Before,
    /// New ones alone, none of which ever started.
    New,
    /// Anything else: a new one that ran, or nothing at all, as a stop of the stack leaves it
    /// whether the new one ran or not.
    Untold,
}

/// Which of `stood` and what an install made after them stands among `held`.
fn standing(stood: &[Stood], held: &[&Container]) -> Stands {
    let made: Vec<Lifecycle> = held
        .iter()
        .filter(|container| stood.iter().any(|one| one.service == container.service))
        .filter(|container| stood.iter().all(|one| one.id != container.id))
        .map(|container| container.lifecycle)
        .collect();
    let there = |one: &&Stood| held.iter().any(|container| container.id == one.id);
    let kept = stood.iter().filter(there).count();
    let never_ran = made.iter().all(|now| *now == Lifecycle::Created);
    match (never_ran, kept, made.len()) {
        (true, all, _) if all == stood.len() => Stands::Before,
        (true, 0, 1..) => Stands::New,
        _ => Stands::Untold,
    }
}

/// What the move `begun` says was cut off comes to: undone around the container from before it,
/// which is started again where it ran; put back whole, as a move that failed is, where the new
/// one took its place and never started; and left to be stopped otherwise.
///
/// # Errors
///
/// Why, where the engine cannot say what stands, or would not take away what the install made.
pub(super) fn met<'a>(ctx: &'a Ctx, begun: &'a Begun) -> BoxFuture<'a, Result<Met, String>> {
    Box::pin(meeting(ctx, begun))
}

/// What [`met`] comes to, which a start it makes may come round to again.
async fn meeting(ctx: &Ctx, begun: &Begun) -> Result<Met, String> {
    let would = &begun.installed;
    let stood = begun.stood.as_deref().unwrap_or_default();
    let at = would
        .installed_at
        .zip(crate::app::project::directory(ctx))
        .filter(|_| !stood.is_empty());
    let Some((stamp, stack)) = at else {
        return Ok(Met::Plain);
    };
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let listed = listed.map_err(|why| format!("the container engine does not answer: {why}"))?;
    let named = |id: &str| would.services.iter().any(|placed| placed.service == id);
    let held: Vec<&Container> = listed
        .iter()
        .filter(|one| !one.one_off && named(&one.service))
        .collect();
    let left = match standing(stood, &held) {
        Stands::Untold => return Ok(Met::Waits),
        Stands::New => said_left(uninstalled(ctx, would, &stack, stamp).await, None),
        Stands::Before => {
            let made: Vec<String> = held
                .iter()
                .filter(|one| stood.iter().all(|before| before.id != one.id))
                .map(|one| one.id.clone())
                .collect();
            asked_alone(ctx, &["rm", "--force"], &made).await?;
            let back = files_back(ctx, would, &stack, stamp).await;
            said_left(back, started_again(ctx, stood, &held).await)
        }
    };
    let note = Note::of(would, left);
    before::noted(ctx, &would.plugin, &note).map_err(|why| why.to_string())?;
    Ok(Met::Back)
}

/// Each of `stood` that ran before and stands still among `held` started again, but one lemonfiber
/// halted itself; why not, where the engine would not, and where one is tied to a network that
/// went, which no engine starts and the next start creates again.
async fn started_again(ctx: &Ctx, stood: &[Stood], held: &[&Container]) -> Option<String> {
    let halted = crate::app::engine::halted::load(ctx);
    let owed: Vec<&Container> = held
        .iter()
        .copied()
        .filter(|container| at_rest(container.lifecycle) && !halted.holds(container))
        .filter(|container| stood.iter().any(|one| one.ran && one.id == container.id))
        .collect();
    let services: Vec<String> = owed.iter().map(|one| one.service.clone()).collect();
    let loose = crate::app::project::loose(ctx, &services, &[]).await;
    let (tied, owed): (Vec<&Container>, Vec<&Container>) = owed
        .into_iter()
        .partition(|one| loose.iter().any(|gone| gone.service == one.service));
    let ids: Vec<String> = owed.iter().map(|one| one.id.clone()).collect();
    let refused = asked_alone(ctx, &["start"], &ids).await.err();
    refused.or_else(|| (!tied.is_empty()).then(|| NETWORK_GONE.to_owned()))
}

/// Why one tied to a network that went was not started, and what starts it.
const NETWORK_GONE: &str = "a network it was on is gone; lemonfiber up creates it again";

/// Whether a container in `lifecycle` stands still until it is started.
const fn at_rest(lifecycle: Lifecycle) -> bool {
    matches!(
        lifecycle,
        Lifecycle::Created | Lifecycle::Exited | Lifecycle::Dead
    )
}

/// What `back` left standing, and why what ran before could not be started, each in one line.
fn said_left(back: Reversal, unstarted: Option<String>) -> Vec<String> {
    let left = back.left.into_iter();
    left.map(|one| format!("{}: {}", one.target, one.because))
        .chain(unstarted.map(|why| format!("it could not be started again: {why}")))
        .collect()
}

/// What is kept of a move that was undone until an act says it.
#[derive(Debug, Serialize, Deserialize)]
struct Note {
    /// What the part calls itself.
    name: String,
    /// The command that makes the move again.
    command: String,
    /// What was left standing, and why.
    left: Vec<String>,
}

impl Note {
    /// What is kept of the move of `would`, which `left` something standing or nothing.
    fn of(would: &Installed, left: Vec<String>) -> Self {
        Self {
            name: super::named(would).to_owned(),
            command: command(would),
            left,
        }
    }

    /// It said, with what makes the move again.
    fn said(self) -> Wiring {
        let made = format!(
            "its move into a plugin was cut off before the new one ran, so the one from before was \
             kept; {} moves it",
            self.command
        );
        let state = if self.left.is_empty() {
            State::LeftOff { reason: made }
        } else {
            State::Failed {
                detail: format!("{made}. Not put back: {}", self.left.join("; ")),
            }
        };
        Wiring::settled(format!("{} left as it was", self.name), state)
    }
}

/// Each move that was undone since an act last said so, said once: nothing on a rehearsal.
pub(crate) fn told(ctx: &Ctx) -> Vec<Wiring> {
    if ctx.dry_run {
        return Vec::new();
    }
    let notes: Vec<Note> = before::untold(ctx);
    notes.into_iter().map(Note::said).collect()
}

/// Each container that stands where a service of `would` is to stand, before its install
/// begins, or that stood there before the one of it that was cut off; nothing where that one's
/// record does not say, or where the engine does not.
pub(in crate::app::plugins) async fn stood(ctx: &Ctx, would: &Installed) -> Option<Vec<Stood>> {
    let registered = crate::app::plugins::read_or_empty(ctx);
    if registered.holds(&would.plugin).is_none() {
        match before::begun(ctx, &would.plugin) {
            Ok(None) => {}
            earlier => return earlier.ok().flatten()?.stood,
        }
    }
    let listed = ctx.seams.engine.list(&ctx.settings.project).await.ok()?;
    let places = would.services.iter().filter_map(|one| one.replaces.clone());
    let places: BTreeSet<String> = places.collect();
    let stood = listed
        .into_iter()
        .filter(|one| !one.one_off && places.contains(&one.service))
        .map(|one| Stood {
            ran: !at_rest(one.lifecycle),
            id: one.id,
            service: one.service,
        });
    Some(stood.collect())
}
