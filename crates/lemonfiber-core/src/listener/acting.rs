//! The listener served for one act: by the act itself where no other run holds it, for as
//! long as the act runs.

use std::future::Future;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

use super::holding::{held_elsewhere, looked, Look, Standing};
use super::record::{self, Holder};
use super::{answers, HOSTED};
use crate::app::{Ctx, Hostable};
use crate::config::held::Hold;

/// How long an act waits for the run that holds the listener to serve it on the port kept.
const WITHIN: Duration = Duration::from_secs(40);

/// How often it looks.
const EVERY: Duration = Duration::from_millis(250);

/// How long a run waiting for the listener is given to take it over from an act.
const TAKEN_OVER: Duration = Duration::from_secs(6);

/// What is said while an act waits.
const WAITING: &str = "waiting for the address the stack's services reach the core at to be \
                       served, which the lemonfiber run that serves it does within seconds";

/// The listener served for one act: by this run until this is dropped, or by the run that
/// holds it.
pub(crate) struct Served {
    /// What this run serves with, where it does.
    standing: Standing,
    /// That an act has the listener served, for a run that would find nothing here needing
    /// it before the act is recorded.
    _acting: Option<Hold>,
}

/// What the act under way has the listener served with, or why it is not, held until the act
/// ends.
#[derive(Default)]
pub struct Act(Mutex<Option<Result<Served, String>>>);

impl Act {
    /// Hold what serves the listener until the act ends, unless the act serves it already.
    pub(crate) fn hold(&self, listening: Option<Result<Served, String>>) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let serves = matches!(&*held, Some(Ok(served)) if served.standing.serves());
        if listening.is_some() && !serves {
            *held = listening;
        }
    }

    /// What was held, held no more.
    fn taken(&self) -> Option<Result<Served, String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// Lets go of what an act has the listener served with as it is dropped, so an act stopped
/// part-way leaves nothing served.
struct Ending<'a>(&'a Act);

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        drop(self.0.taken());
    }
}

/// What `act`, which `ctx` carries out, comes to, the listener let go of once it has, and
/// where it is stopped before.
pub(crate) async fn during<T>(ctx: &Ctx, act: impl Future<Output = T>) -> T {
    let _ending = Ending(&ctx.act);
    let came = act.await;
    Box::pin(ended(ctx)).await;
    came
}

/// Let go of what the act `ctx` carries out has the listener served with, as it ends, and say
/// through the context's narrator where nothing answers the stack's services from then on.
async fn ended(ctx: &Ctx) {
    let why = match ctx.act.taken() {
        None => None,
        Some(Err(why)) => Some(why),
        Some(Ok(served)) => outlasting(ctx, served).await.err(),
    };
    if let Some(why) = why {
        ctx.narrator.say(&why).await;
    }
}

/// Have the listener served on the port kept, now: by the run that holds it, or by this one
/// where none does, until what this answers is dropped. On a rehearsal nothing is served,
/// and what a run last served is answered.
///
/// # Errors
///
/// Why no run serves it.
pub(crate) async fn served(ctx: &Ctx) -> Result<Served, String> {
    let mut standing = Standing::default();
    if ctx.dry_run {
        record::read(ctx)?.reached(ctx)?;
        return Ok(Served {
            standing,
            _acting: None,
        });
    }
    let acting = record::at(ctx).and_then(|path| Hold::tried(&record::acting(&path)));
    let began = Instant::now();
    let mut said = false;
    loop {
        if ctx.listening.serves() {
            match looked(ctx, Holder::Act, &mut standing, false).await {
                Look::Refused(why) => return Err(why),
                Look::Unwanted => return Err(UNWANTED.to_owned()),
                Look::Here(_) | Look::Elsewhere | Look::Waiting => {}
            }
        } else if !held_elsewhere(ctx) {
            return Err(unserved());
        }
        let kept = record::read(ctx)?;
        if (standing.serves() || held_elsewhere(ctx)) && kept.reached(ctx).is_ok() {
            return Ok(Served {
                standing,
                _acting: acting,
            });
        }
        if began.elapsed() >= WITHIN {
            return Err(kept.refused.unwrap_or_else(|| {
                format!(
                    "the lemonfiber run that serves the address the stack's services reach \
                     the core at did not within {} seconds",
                    WITHIN.as_secs()
                )
            }));
        }
        if !said {
            ctx.narrator.say(WAITING).await;
            said = true;
        }
        tokio::time::sleep(EVERY).await;
    }
}

/// Why an act is served nothing where nothing was settled to need it.
const UNWANTED: &str = "nothing here tells the core what happened or draws its metrics";

/// Why nothing is served where no run holds the listener and this one has no sockets.
fn unserved() -> String {
    format!(
        "nothing serves the address the stack's services reach the core at. Nothing is told or \
         drawn until this has run: {HOSTED}"
    )
}

/// Let go of what an act was `served` and say whether the listener still answers once it
/// has: the background job is given a moment to take it over where the act served it. Where
/// nothing here needs it any more it is wanted no more, and nothing is owed.
///
/// # Errors
///
/// Why it answers no more, naming the command that has it served.
pub(crate) async fn outlasting(ctx: &Ctx, served: Served) -> Result<(), String> {
    let ours = served.standing.serves();
    drop(served);
    if crate::seed::run::settled_fillers(ctx).is_some_and(|fillers| !super::needed(&fillers)) {
        return super::holding::taken_back(ctx);
    }
    let began = Instant::now();
    let hosted = ours && crate::app::hosting::keeping(ctx, Hostable::Metrics).await;
    loop {
        let answered = answers(ctx).await.map(|_| ());
        if answered.is_ok() || !hosted || began.elapsed() >= TAKEN_OVER {
            return answered;
        }
        tokio::time::sleep(EVERY).await;
    }
}

#[cfg(test)]
mod tests;
