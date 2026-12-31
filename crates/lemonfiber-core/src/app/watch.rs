//! Guarding the data location while the stack runs over it.
//!
//! A watch stats the data root on an interval and, the moment it is gone or has
//! become a different volume — a drive unplugged from under a surviving mount
//! point — stops the services rather than letting them write a phantom library
//! onto whatever is left. It never restarts them: whether the state that came
//! back is trustworthy is the operator's call, not this one's. While it holds, it
//! passes the egress guard's forwarded port on each minute, as long as the stack runs.
//!
//! Split out of the dispatcher for cohesion — the verbs each already live in
//! their own `app` submodule, and the watch is a self-contained feature with its
//! own codes, its own loss taxonomy, and one entry point (`supervise`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::dashboard::pace::{Paced, Readings};
use crate::error::{Problem, Remedy, State};
use crate::model::{SupervisionReport, Vigil};
use crate::ports::filesystem::{Presence, Volume};
use crate::stack::compose::Action;

use super::ctx::Wakes;
use super::engine::grounded::{self, Standing};
use super::engine::invocation;
use super::watcher::covering::GUARD;
use super::Ctx;
use crate::error::codes::watch::{ALREADY_GONE, NOTHING_TO_WATCH};

mod asking;
mod held;
pub(in crate::app) mod over;
mod recording;

use asking::{Asking, PATIENCE};
use held::{guarding, used, Halt, Held};
use over::{Ended, Over, Turned};

/// How often a watch re-checks that the data root is still there.
///
/// Frequent enough to stop the services before much is written into a vanished
/// mount, and no more, because the check is a stat and doing it in a tight loop
/// would spin a core to catch an event that arrives in seconds at worst.
pub const WATCH: Duration = Duration::from_secs(5);

/// What a run that only said what a watch would do puts where the ending goes.
///
/// Said rather than left empty, because the field is read by a caller that has no
/// reason to look at `would` first, and a blank reason reads as a watch that ended
/// for no reason anybody wrote down.
const NOTHING_WAS_WATCHED: &str = "nothing was watched: this run said what a watch \
     would do and kept none";

/// How a watch ended.
enum Loss {
    /// The data root's path is no longer there at all.
    Vanished,
    /// The path is there, but on a different volume than it started on — the
    /// shape of a drive pulled out from under a surviving mount point.
    Moved,
}

/// Whether the data root is still the one the watch began guarding.
enum Availability {
    /// Present, and the same volume as before.
    Holding,
    /// Lost, and how.
    Lost(Loss),
}

/// Read a fresh presence against the one the watch started with.
///
/// A path on a different volume is a loss, not a presence: it is what a mount
/// point left behind by an unplugged drive looks like, and treating it as "still
/// there" is exactly the mistake that lets the services write a phantom library
/// onto the system disk.
fn assess(baseline: u64, current: Presence) -> Availability {
    match current {
        Presence::Gone => Availability::Lost(Loss::Vanished),
        Presence::On(volume) if volume == baseline => Availability::Holding,
        Presence::On(_) => Availability::Lost(Loss::Moved),
        // A reading that could not be taken is not a loss. A permission error or
        // an interrupted stat says nothing about whether the drive is still
        // there, so the watch holds and lets a later poll settle it rather than
        // stopping the stack on a hiccup.
        Presence::Unknown => Availability::Holding,
    }
}

/// Why a wake came to nothing where nothing said whether a data location is there.
const UNASKED: &str = "This machine did not say whether the data location is still there.";

/// Why a wake came to nothing where the drive the settings name does not answer. Which drive
/// that is, is said only where it is read, from the settings.
pub(crate) const SILENT: &str = "The drive your data is on does not answer.";

/// Why one did where a drive guarded beside it, from before the data moved, does not.
const SILENT_BEFORE: &str = "The drive your data was on before it moved does not answer.";

/// Why one did while the drive is looked for again as a guard begins.
const ABSENT: &str = "The drive your data is on is not there.";

/// A data location a watch guards, and the volume it is held to.
struct Guarded<'a> {
    root: PathBuf,
    volume: u64,
    looking: Asking<'a, Presence>,
}

impl Guarded<'_> {
    const fn new(root: PathBuf, volume: u64) -> Self {
        Self {
            root,
            volume,
            looking: Asking::new(),
        }
    }
}

/// What a watch does beside guarding, each at its own pace.
const BESIDE: [Paced; 4] = [
    Paced::Forwarded,
    Paced::Healed,
    Paced::Forgotten,
    Paced::CheckedIn,
];

/// Every data location a watch guards, over the drives it asks.
///
/// The one the settings name is guarded from the moment it is there. One guarded before it
/// stays guarded for as long as a running container mounts it.
struct Guarding<'a> {
    drives: &'a dyn Volume,
    guarded: Vec<Guarded<'a>>,
    /// The location the settings name that is not guarded yet, as it is looked for.
    coming: Asking<'a, (PathBuf, Presence)>,
}

/// What a look at every guarded location found.
enum Look {
    Holding,
    /// This machine would not say of one of them whether it is there.
    Unsaid,
    /// One of them did not answer in time: the one the settings name, where `named`.
    Silent {
        named: bool,
    },
    Lost(PathBuf, Loss),
}

impl Guarding<'_> {
    /// Look at every location, letting go of one that is lost where another has taken its
    /// place and nothing runs over it any more.
    async fn look(&mut self, ctx: &Ctx) -> Look {
        let named = ctx.settings.data_root.as_deref();
        let replaced = self.guards(named);
        let mut look = Look::Holding;
        let mut kept = Vec::new();
        for mut one in std::mem::take(&mut self.guarded) {
            let (drives, root) = (self.drives, one.root.clone());
            let presence = one
                .looking
                .answer(|| async move { drives.presence(&root).await })
                .await;
            let unsaid = matches!(presence, Some(Presence::Unknown));
            match presence.map(|presence| assess(one.volume, presence)) {
                None => {
                    let here = named.is_none_or(|named| named == one.root);
                    let before = matches!(look, Look::Silent { named: true });
                    look = Look::Silent {
                        named: here || before,
                    };
                }
                Some(Availability::Holding) => {
                    if unsaid && matches!(look, Look::Holding) {
                        look = Look::Unsaid;
                    }
                }
                Some(Availability::Lost(loss)) => {
                    let here = named == Some(one.root.as_path());
                    if replaced && !here && !used(ctx, &one.root).await {
                        continue;
                    }
                    return Look::Lost(one.root, loss);
                }
            }
            kept.push(one);
        }
        self.guarded = kept;
        look
    }

    /// Guard the location the settings name once it is there, and let go of each other one
    /// nothing runs over any more.
    async fn follow(&mut self, ctx: &Ctx) {
        let Some(named) = ctx.settings.data_root.as_deref() else {
            return;
        };
        if !self.guards(Some(named)) {
            let (drives, root) = (self.drives, named.to_path_buf());
            let found = self.coming.answer(|| async move {
                let presence = drives.presence(&root).await;
                (root, presence)
            });
            match found.await {
                Some((root, Presence::On(volume))) if root == named => {
                    self.guarded.push(Guarded::new(root, volume));
                }
                _ => return,
            }
        }
        for one in std::mem::take(&mut self.guarded) {
            if one.root == named || used(ctx, &one.root).await {
                self.guarded.push(one);
            }
        }
    }

    fn guards(&self, root: Option<&Path>) -> bool {
        self.guarded
            .iter()
            .any(|one| Some(one.root.as_path()) == root)
    }
}

/// Poll every guarded location until one is lost, and say which and how, passing the
/// forwarded port on and checking in to its heartbeat each minute while they hold.
///
/// What it does beside the poll reads the settings again. Where they cannot be read, or a
/// location does not answer, the guarding goes on and nothing else is done but keeping why the
/// wake came to nothing.
async fn watch_until_lost(
    held: &mut Held<'_>,
    mut guarding: Guarding<'_>,
    interval: Duration,
) -> (PathBuf, Loss) {
    let mut readings = Readings::default();
    loop {
        tokio::time::sleep(interval).await;
        let unasked = match guarding.look(held.ctx()).await {
            Look::Lost(root, loss) => return (root, loss),
            Look::Silent { named } => {
                let why = if named { SILENT } else { SILENT_BEFORE };
                held.came_to(Some(why)).await;
                continue;
            }
            Look::Holding => None,
            Look::Unsaid => Some(UNASKED),
        };
        let now = held.ctx().seams.clock.now();
        let due: Vec<Paced> = BESIDE
            .into_iter()
            .filter(|paced| readings.due(*paced, now))
            .collect();
        if due.is_empty() {
            continue;
        }
        for paced in &due {
            readings.read(*paced, now);
        }
        if !held.read().await {
            continue;
        }
        guarding.follow(held.ctx()).await;
        for paced in due {
            beside(held, paced, unasked).await;
        }
    }
}

/// Do the one thing `paced` names, checking in with why the wake came to nothing where it did.
async fn beside(held: &mut Held<'_>, paced: Paced, unasked: Option<&'static str>) {
    match paced {
        Paced::Forwarded => super::forwarding::watched(held.ctx()).await,
        Paced::Healed => super::healing::paced(held.ctx()).await,
        Paced::Forgotten => crate::seed::run::forget_settled(held.ctx()).await,
        _ => held.came_to(unasked).await,
    }
}

/// Watch the data root while the given forms run, or the ones last started where none are
/// given, and stop them the moment it is lost — never restarting it, because whether the state that came back is
/// trustworthy is the operator's call, not this one's. Where the settings went with the
/// drive, the stop goes by the last ones the watch could read.
///
/// One that begins over a location that is not there looks for it for as long as a start does.
/// What the engine started over it before then is restarted where it turns up, and stopped where
/// it does not, which ends the watch. Where nothing runs over it, it goes on looking.
///
/// Where the engine runs on another machine, no drive of this one is taken for lost.
///
/// # Errors
///
/// Returns a [`Problem`] where there is no data location configured to watch, or
/// where a rehearsal finds it away.
pub async fn supervise(
    ctx: &Ctx,
    volume: &dyn Volume,
    forms: &[String],
    interval: Duration,
) -> Result<SupervisionReport, Box<Problem>> {
    let Some(root) = ctx.settings.data_root.as_deref() else {
        return Err(Box::new(nothing_to_watch()));
    };
    // A rehearsal stops here, and it is the one command where that is not the same
    // shape as everywhere else: the step this leaves out is not the last one but all
    // of them, because a watch is a wait. Running it as a rehearsal would hold the
    // terminal until somebody unplugged the drive, which is a worse answer than the
    // refusal it replaces. What it reports instead is the watch itself — where it
    // would look, how often, and the invocation it would run the moment that location
    // went — and a location that is not there is refused, because it is not one a watch
    // would have held either.
    if ctx.dry_run {
        return match grounded::standing(ctx, volume, root).await {
            Standing::On(_) => would_watch(ctx, root, &guarding(ctx, forms), interval).await,
            Standing::Unsaid | Standing::Away(_) => Err(Box::new(already_gone(root))),
        };
    }

    super::boot::guard_settled(ctx);
    let volume: &dyn Volume = if ctx.settings.docker.is_remote() {
        &Elsewhere
    } else {
        volume
    };
    let found = first_look(ctx, volume, root).await;
    let mut held = Held::of(ctx, forms).await;
    let baseline = match Box::pin(begun(ctx, volume, root, (&mut held, found))).await {
        Ok(baseline) => baseline,
        Err(Missing(halt, why)) => {
            let reason = format!("the data drive is missing: {}", why.summary);
            return Ok(ended(ctx, held.forms(), reason, halt).await);
        }
    };
    let locations = Guarding {
        drives: volume,
        guarded: vec![Guarded::new(root.to_path_buf(), baseline)],
        coming: Asking::new(),
    };
    let (gone, loss) = Box::pin(watch_until_lost(&mut held, locations, interval)).await;

    // The stop is attempted whatever its outcome: the data root is gone either
    // way, and reporting that the services could not be stopped is more use than
    // refusing to report the loss at all.
    let halt = Box::pin(held.stop(&gone)).await;

    Ok(ended(ctx, held.forms(), describe_loss(&loss), halt).await)
}

/// A watch over `forms` that ended for `reason`, once that is written down, and what stopping
/// them came to.
async fn ended(ctx: &Ctx, forms: &[String], reason: String, halt: Halt) -> SupervisionReport {
    recording::ended(ctx).await;
    SupervisionReport {
        rehearsed: false,
        forms: forms.to_vec(),
        reason,
        stopped: halt.stopped,
        services: halt.services,
        unstopped: halt.unstopped,
        outside: halt.outside,
        starts_again: Some(over::starts_again(forms)),
        guards_again: over::installed(ctx).await,
        would: None,
    }
}

/// The drives of another machine, which holds the data where the engine runs there: nothing here
/// says of them that they went.
struct Elsewhere;

#[async_trait::async_trait]
impl Volume for Elsewhere {
    async fn presence(&self, _path: &Path) -> Presence {
        Presence::On(grounded::ELSEWHERE)
    }
}

/// The drive stayed away as a watch began while services ran over where it was, with what
/// stopping them came to and why the location counts as missing.
struct Missing(Halt, Box<Problem>);

/// The volume a watch over `root` begins on, `found` at the first look, once what the engine
/// brought back before it is put right: restarted where the drive turned up behind it, and
/// stopped where the drive stays away for as long as a start looks for it. A drive that stays
/// away with nothing over it is waited for, as one that does not answer is, which stops and
/// restarts nothing, and as an engine that does not answer.
async fn begun(
    ctx: &Ctx,
    volume: &dyn Volume,
    root: &Path,
    (held, mut found): (&mut Held<'_>, Standing),
) -> Result<u64, Missing> {
    let mut away = false;
    loop {
        match found {
            Standing::On(baseline) => {
                let over = ran_over(ctx, root, held);
                if away {
                    over.restart().await;
                } else {
                    over.restart_blind().await;
                }
                return Ok(baseline);
            }
            Standing::Unsaid => {}
            Standing::Away(_) => away = true,
        }
        held.came_to(Some(if away { ABSENT } else { UNASKED }))
            .await;
        let looks = (grounded::LOOKS, grounded::AGAIN);
        match over::awaited(ctx, volume, root, looks).await {
            Turned::Up { volume, .. } => {
                ran_over(ctx, root, held).restart().await;
                return Ok(volume);
            }
            Turned::Away(why) if super::boot::engine_in_time(ctx).await => {
                match ran_over(ctx, root, held)
                    .stop(volume, grounded::AGAIN)
                    .await
                {
                    Ended::Stopped(halt) if !halt.found_nothing() => {
                        return Err(Missing(halt, why));
                    }
                    Ended::Back(baseline) => return Ok(baseline),
                    Ended::Stopped(_) | Ended::Quiet => {}
                }
            }
            Turned::Away(_) | Turned::Quiet => {}
        }
        found = first_look(ctx, volume, root).await;
    }
}

/// The services `held` guards that run over `root`.
fn ran_over<'a>(ctx: &'a Ctx, root: &'a Path, held: &Held<'_>) -> Over<'a> {
    Over::services(ctx, root, held.services(), recording::WATCH)
}

/// What the first look at the data location finds. One that does not answer in time is kept as
/// a wake that came to nothing, since nothing is guarded until it does.
async fn first_look(ctx: &Ctx, volume: &dyn Volume, root: &Path) -> Standing {
    let mut looking = Box::pin(grounded::standing(ctx, volume, root));
    if let Ok(found) = tokio::time::timeout(PATIENCE, &mut looking).await {
        return found;
    }
    Wakes::of(ctx, GUARD).await.came_to(ctx, Some(SILENT)).await;
    looking.await
}

/// The watch this run would have kept, reported in place of keeping it.
///
/// The invocation comes from the same prelude a real stop is built by, rather than
/// from a sentence written here that says what that prelude produces. Two accounts of
/// one argv is one account nobody runs, and the one nobody runs is the one that stops
/// being true — which on this command would not be found out until a drive was pulled.
///
/// # Errors
///
/// Returns the [`Problem`] the stop itself would give where the stack cannot be read,
/// resolved or written — met here, before the wait, rather than at the end of one.
async fn would_watch(
    ctx: &Ctx,
    root: &Path,
    forms: &[String],
    interval: Duration,
) -> Result<SupervisionReport, Box<Problem>> {
    let command = invocation(ctx, forms, &Action::Stop(Vec::new()))
        .await?
        .command;
    Ok(SupervisionReport {
        rehearsed: false,
        forms: forms.to_vec(),
        reason: NOTHING_WAS_WATCHED.to_owned(),
        stopped: false,
        services: Vec::new(),
        unstopped: Vec::new(),
        outside: Vec::new(),
        starts_again: None,
        guards_again: None,
        would: Some(Vigil {
            root: root.display().to_string(),
            every: interval.as_secs(),
            command,
        }),
    })
}

/// The one-line reason a watch ended, for the operator.
fn describe_loss(loss: &Loss) -> String {
    match loss {
        Loss::Vanished => "the data location is no longer present".to_owned(),
        Loss::Moved => "the data location is now a different volume — the drive holding it was \
                        most likely disconnected"
            .to_owned(),
    }
}

/// The problem for a watch with no data location to guard.
fn nothing_to_watch() -> Problem {
    Problem::new(
        NOTHING_TO_WATCH,
        "There is no data location to watch",
        "A watch guards the directory your downloads and library live in, and none is configured \
         yet, so there is nothing for it to guard.",
        Remedy::new("Run setup to choose a data location, then start the watch again"),
    )
    .in_state(State::Guided)
}

/// The problem for a watch whose data location is gone before it starts.
fn already_gone(root: &Path) -> Problem {
    Problem::new(
        ALREADY_GONE,
        format!("The data location {} is not available", root.display()),
        "A watch that begins now looks for the location until it is there, and guards nothing \
         before that.",
        Remedy::new("Connect the drive or mount holding the data location, then start the watch"),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
