//! One lifecycle operation on a stack at a time.
//!
//! Two `lemonfiber` runs against one stack are not two operations that happen to
//! overlap — they are two processes issuing Compose commands about the same
//! containers, and what the stack ends up doing is decided by whichever one Docker
//! serves second. An operator who typed `down` in one terminal while `up` was still
//! working in another gets a stack in a state neither command asked for, and no
//! report saying so, because each command reports only what it did.
//!
//! So an operation claims the stack before it starts and gives it back when it ends.
//!
//! **The claim is one call, not a look followed by a write.** Between a look and a
//! write there is a window, and a lock with a window in it is not a lock — which is
//! why [`crate::ports::filesystem::FileSystem::claim`] exists as a port method at all
//! rather than being assembled here out of two.
//!
//! **A second operation waits for its turn.** Being told to come back later is not
//! the same as being made to wait: the second operator has to notice the refusal,
//! decide it was about timing rather than about their command, and type it again —
//! and two browser tabs half a second apart turn one of them into a failure for no
//! reason the person reading it can see. So a claim that does not land at once is
//! taken as soon as the run holding it gives the stack back, and what the second
//! operator asked for happens, late rather than not at all.
//!
//! **Waiting is not a queue with an order in it.** Whichever waiter happens to look
//! first when the stack comes free takes it, which for the two clients this is
//! actually about is the same thing. An order between three would mean each of them
//! writing down its arrival somewhere — a second shared file, with every failure mode
//! the first one has and one more, since a waiter that dies leaves its place in the
//! line behind it. That is a large mechanism for a distinction nobody watching a
//! stack come up could tell had been made.
//!
//! **A claim whose holder has gone is taken at once.** The claim records the process
//! that wrote it, and this machine is asked whether that process is still running —
//! at the first look and every ten seconds after, rather than on every look, because
//! asking means running a program. A run that was killed holding the stack has left
//! nothing to wait for, so the stack is taken from it the way `--force` takes it, and
//! the run says what it took the stack from. A process this machine says is running
//! is waited on, and so is one it will not answer about: a process id is reused once
//! its process has gone, and a wait nobody needed is the side to be wrong on.
//!
//! **The wait is bounded, because the holder can be alive and stuck.** A run that is
//! still there and never finishes would otherwise be a terminal that never comes
//! back — indistinguishable from a hang, and with nothing said about the one thing
//! that would fix it. The bound is what turns it back into a refusal an operator can
//! act on.
//!
//! **A refusal names the operation, not the process.** A process id is the wrong
//! noun for the case this feature exists for: two browser tabs on one server share a
//! process, so "another lemonfiber (pid 41207)" names the reader's own run back at
//! them. What is actually in the way is an operation — an `up`, a `down`, a switch —
//! and the claim records which, so that is what is said. The process id stays in the
//! file for whoever opens it, and is used here only to tell this server's own work
//! from another run's, which are two different things for an operator to do about.
//!
//! **A rehearsal claims nothing.** It changes nothing, so it takes nothing away from
//! a run that is changing something — and being unable to rehearse while a real run
//! is in flight would make the safe command the awkward one.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use crate::app::Ctx;
use crate::error::codes::life::UNCLAIMABLE;
use crate::error::{Problem, Remedy};
use crate::plural::s;
use crate::ports::process::Survivor;
use crate::ports::{FileSystem, Runner};

pub(crate) mod left;

/// What the claim is called, beside the settings it belongs to.
pub const LOCKFILE: &str = "lifecycle.lock";

/// How often a run waiting for its turn looks again.
///
/// Half a second, which is the interval a start already polls the engine on: short
/// enough that the stack is taken up when it is free rather than at the end of some
/// interval long enough to notice, and long enough that a run waiting out the whole
/// bound costs six hundred reads of a small file rather than a spin.
const AGAIN: Duration = Duration::from_millis(500);

/// How long a run waits for its turn before giving up on it.
///
/// Five minutes, sized against the operation most likely to be in the way rather
/// than against a person's patience: a first `up` on a slow disk spends three
/// minutes waiting for services to settle before it gives the stack back, and a
/// bound under that would refuse the very case waiting was added for. Everything
/// with an ending longer than this — the hour a teardown can spend letting downloads
/// finish — happens *outside* the claim on purpose, so it is not what this waits on.
const TURN: Duration = Duration::from_secs(300);

/// How many looks go by between asking whether the holder is still running.
///
/// Twenty, which at [`AGAIN`] is every ten seconds: asking runs a program, and a run
/// waiting out the whole bound behind a live holder asks thirty times rather than six
/// hundred.
const ASKED_EVERY: u32 = 20;

/// What is said once the wait is over and this run has the stack.
const TOOK_IT: &str = "the other operation finished — taking the stack now";

/// A stack claimed by this operation, to be given back when it ends.
///
/// Holds nothing where there was nothing to claim, so a caller does the same thing
/// either way rather than remembering which case it is in.
///
/// Given back when it is dropped as well as when it is released. Work that is
/// ended before it finishes — a browser releasing the job it was handed — never
/// reaches the line that releases it, and a claim held by this server's own process
/// is never taken as abandoned, so without this every later operation would wait
/// out its whole turn and be refused until the server restarted.
pub struct Claim(Option<Held>);

/// The claim file, and the filesystem it is removed through.
struct Held {
    path: PathBuf,
    /// What this operation wrote, so a claim another took by force is not removed with it.
    written: String,
    filesystem: Arc<dyn FileSystem>,
    /// Asked for what may still run of what this operation stopped.
    runner: Arc<dyn Runner>,
}

impl Held {
    /// Remove the claim, where it is still the one this operation wrote. One cut short after
    /// it was written, as by a disk that filled up, still is. Where something of what was
    /// stopped may still run, the claim stays and names it.
    async fn given_back(self) {
        let standing = self.filesystem.read(&self.path).await;
        if !standing.is_some_and(|standing| self.written.starts_with(&standing)) {
            return;
        }
        let left = self.runner.remaining().await;
        if left.is_empty() {
            self.filesystem.remove(&self.path).await;
        } else {
            let naming = left::naming(&self.written, &left);
            self.filesystem.write(&self.path, &naming).await;
        }
    }
}

impl Drop for Claim {
    /// Dropping cannot wait, so the removal is handed to the runtime the work was
    /// running on. Outside a runtime there is nothing to hand it to, and the claim
    /// stays for `--force` or the next run that finds its process gone.
    fn drop(&mut self) {
        if let (Some(held), Ok(runtime)) = (self.0.take(), tokio::runtime::Handle::try_current()) {
            runtime.spawn(async move { held.given_back().await });
        }
    }
}

/// Claim the stack for this operation, waiting for whatever has it to finish.
///
/// `doing` is what this operation will be recorded as, and is what the *next* run to
/// ask is told is in the way. It comes from the caller rather than from anything
/// here, because a Compose verb is the right word for only one of the three: a
/// lifecycle action is its verb, a switch is neither of the two invocations it makes,
/// and an update is a dozen of them under one word the history already uses.
///
/// # Errors
///
/// Returns the [`Problem`] naming the operation that still holds the stack once this
/// one has waited as long as it is going to, with what it would take to overrule it.
pub async fn claimed(ctx: &Ctx, doing: &str) -> Result<Claim, Box<Problem>> {
    let Some(path) = lockfile(ctx) else {
        return Ok(Claim(None));
    };
    if ctx.dry_run {
        if ctx.seams.filesystem.read(&path).await.is_some() {
            ctx.narrator.say(&beside(ctx, &path).await).await;
        }
        return Ok(Claim(None));
    }
    if ctx.force {
        taken_away(ctx, &path).await?;
    }
    queued(ctx, &path, doing).await
}

/// Take the stack the moment it is free, or say what still has it when the wait is
/// spent.
///
/// The claim is attempted before anything is said, so the ordinary case — nothing
/// holds the stack — costs one file write and narrates nothing. Only a run that
/// actually has to wait says that it is waiting, and it says so once rather than on
/// every look: a line repeated twice a second is one whoever is reading scrolls past.
async fn queued(ctx: &Ctx, path: &Path, doing: &str) -> Result<Claim, Box<Problem>> {
    let written = marker(ctx, doing);
    let mut waited = Duration::ZERO;
    let mut looks: u32 = 0;
    let mut taken = false;
    let mut unwritten = false;
    let configured = configured(ctx).await;
    loop {
        if configured && !self::configured(ctx).await {
            return Err(Box::new(removed_meanwhile(waited)));
        }
        let claimed = match ctx.seams.filesystem.claim(path, &written).await {
            Err(fault) if unwritten => return Err(Box::new(unclaimable(path, &fault.message))),
            Err(_) => {
                unwritten = true;
                tokio::time::sleep(AGAIN).await;
                continue;
            }
            Ok(claimed) => claimed,
        };
        unwritten = false;
        if claimed {
            // Said only to somebody who was told to wait, and not to one already told
            // the stack was taken from a run that had gone. Whoever read the waiting
            // line is owed the moment it stopped being true, and whoever never saw one
            // has nothing to be told the end of.
            if !waited.is_zero() && !taken {
                ctx.narrator.say(TOOK_IT).await;
            }
            return Ok(Claim(Some(Held {
                path: path.to_path_buf(),
                written,
                filesystem: Arc::clone(&ctx.seams.filesystem),
                runner: Arc::clone(&ctx.seams.runner),
            })));
        }
        // Checked after the attempt rather than before it, so the last look before
        // the bound is a real attempt at the claim rather than a sleep followed by a
        // refusal that never tried.
        if looks.is_multiple_of(ASKED_EVERY) && gone(ctx, path).await? {
            looks = 0;
            taken = true;
            continue;
        }
        looks = looks.saturating_add(1);
        if waited >= TURN {
            return Err(Box::new(refusal(ctx, path, waited).await));
        }
        if waited.is_zero() {
            ctx.narrator.say(&meanwhile(ctx, path).await).await;
        }
        tokio::time::sleep(AGAIN).await;
        waited = waited.saturating_add(AGAIN);
    }
}

/// Remove the claim at `path`, whoever wrote it.
///
/// # Errors
///
/// Returns the refusal where it still stands as it did: a run that went on would find it
/// there at every look.
async fn taken_away(ctx: &Ctx, path: &Path) -> Result<(), Box<Problem>> {
    let filesystem = &ctx.seams.filesystem;
    let stood = filesystem.read(path).await;
    filesystem.remove(path).await;
    if stood.is_some() && filesystem.read(path).await == stood {
        return Err(Box::new(unclaimable(
            path,
            "the claim of an earlier run could not be removed",
        )));
    }
    Ok(())
}

/// The refusal for a stack whose claim can be neither written nor removed, because of what
/// the machine said and not of another run.
fn unclaimable(path: &Path, why: &str) -> Problem {
    let directory = path.parent().unwrap_or(path).display();
    Problem::new(
        UNCLAIMABLE,
        format!("lemonfiber cannot write in {directory}"),
        format!(
            "It writes a file there while it works on the stack, so that no two runs do at once, \
             and stopped without doing anything: {why}."
        ),
        Remedy::new("Let the account lemonfiber runs as write there, then try again"),
    )
    .with_detail(format!("The claim would be at {}.", path.display()))
}

/// Whether the settings this run was started with are still there to work with.
async fn configured(ctx: &Ctx) -> bool {
    let settings = ctx.settings.env_file.clone().unwrap_or_default();
    ctx.seams.filesystem.read(&settings).await.is_some()
}

/// The refusal for a run whose configuration was removed while it waited: going on would
/// set the machine up anew with settings somebody has just taken away.
fn removed_meanwhile(waited: Duration) -> Problem {
    Problem::new(
        super::super::ALREADY_WORKING,
        "lemonfiber's configuration was removed while this waited",
        format!(
            "Another run removed it from this machine during the {} this one waited for its \
             turn, so this one stopped without doing anything.",
            counted(waited.as_secs(), "second")
        ),
        Remedy::new("Set lemonfiber up again if you still want it on this machine"),
    )
    .with_detail("lemonfiber setup".to_owned())
}

/// Whether the run holding the stack has gone, having taken the claim from it if so.
///
/// Asked of this machine about the process the claim names. Taken only where the
/// machine says that process is not running, and only while the claim still says what
/// it said when that was asked — another run arriving at the same answer may already
/// have taken the stack, and its claim is not this one's to remove. A claim this
/// process wrote is never asked about: it is another client of this server, still going.
///
/// A claim that names what may still run of an operation that was stopped is taken once none
/// of it does, whoever wrote it, this process too.
///
/// A claim with nothing in it names nobody to ask about: a run stopped between making it and
/// writing it left it. It is taken once it has stood for as long as a run waits, since a run
/// that is still going writes its claim at once.
async fn gone(ctx: &Ctx, path: &Path) -> Result<bool, Box<Problem>> {
    let Some(read) = ctx.seams.filesystem.read(path).await else {
        return Ok(false);
    };
    if read.is_empty() {
        return left_empty(ctx, path).await;
    }
    let held = holding(&read);
    if !held.left.is_empty() {
        return emptied(ctx, path, &read, &held.left).await;
    }
    let Some(pid) = held.pid.parse::<u32>().ok() else {
        return Ok(false);
    };
    if pid == std::process::id() || ctx.running.alive(pid).await != Some(false) {
        return Ok(false);
    }
    if ctx.seams.filesystem.read(path).await.as_deref() != Some(read.as_str()) {
        return Ok(false);
    }
    taken_away(ctx, path).await?;
    ctx.narrator.say(&abandoned(&held)).await;
    Ok(true)
}

/// Whether none of `left`, which the claim `read` at `path` names, still runs, the claim having
/// been taken away if so.
async fn emptied(
    ctx: &Ctx,
    path: &Path,
    read: &str,
    left: &[Survivor],
) -> Result<bool, Box<Problem>> {
    let standing = ctx.seams.runner.standing(left).await;
    if !standing.is_empty() || ctx.seams.filesystem.read(path).await.as_deref() != Some(read) {
        return Ok(false);
    }
    taken_away(ctx, path).await?;
    ctx.narrator.say(ALL_ENDED).await;
    Ok(true)
}

/// What is said when the stack is taken once nothing of a stopped operation runs any more.
const ALL_ENDED: &str =
    "everything an operation that was stopped had started has ended — taking the stack";

/// Everything a stopped operation may have left running on this machine, as the claim on the
/// stack names it.
pub(crate) async fn left_running(ctx: &Ctx) -> Vec<Survivor> {
    match lockfile(ctx) {
        Some(path) => left::standing(ctx, &path).await,
        None => Vec::new(),
    }
}

/// Whether the claim at `path`, which has nothing in it, has stood for as long as a run
/// waits, having been taken away if so.
async fn left_empty(ctx: &Ctx, path: &Path) -> Result<bool, Box<Problem>> {
    let made = ctx.seams.filesystem.written_at(path).await;
    let stood = made.and_then(|made| ctx.seams.clock.now().duration_since(made).ok());
    let standing = ctx.seams.filesystem.read(path).await;
    if stood.is_none_or(|stood| stood < TURN) || standing.is_none_or(|read| !read.is_empty()) {
        return Ok(false);
    }
    taken_away(ctx, path).await?;
    ctx.narrator.say(NOBODYS).await;
    Ok(true)
}

/// What is said when the stack is taken from a claim that names nobody.
const NOBODYS: &str =
    "the claim on the stack names no run and has stood for minutes — taking the stack";

/// What is said when the stack is taken from a run that has gone.
fn abandoned(held: &Holder) -> String {
    let started = held
        .since
        .and_then(|since| UNIX_EPOCH.checked_add(Duration::from_secs(since)))
        .and_then(crate::instant::written)
        .map(|at| format!(", started {at} UTC,"))
        .unwrap_or_default();
    format!(
        "the operation that held the stack{}{started} is no longer running — taking the stack",
        about(&held.doing)
    )
}

/// Give the stack back.
///
/// Best effort and deliberately silent: this runs on the way out of an operation that
/// may already be reporting something worse, and a claim that could not be cleaned up
/// is a `--force` away rather than a second failure to read.
pub async fn released(mut claim: Claim) {
    if let Some(held) = claim.0.take() {
        held.given_back().await;
    }
}

/// Where the claim lives, or nowhere on a machine that keeps no settings.
///
/// Beside the settings rather than beside the stack: two projects sharing one stack
/// directory are two stacks, and the settings are what tell them apart.
pub(super) fn lockfile(ctx: &Ctx) -> Option<PathBuf> {
    ctx.settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(LOCKFILE))
}

/// What a claim says about the run holding it: which process, since when, and what it
/// is doing.
///
/// Three lines. The process answers a question somebody who opens the file has — is
/// that run still there — and the operation answers the one the next client has,
/// which is what it is waiting for. Neither stands in for the other: a claim carrying
/// only the first leaves a refusal naming nothing but a pid.
fn marker(ctx: &Ctx, doing: &str) -> String {
    format!("{}\n{}\n{doing}", std::process::id(), now(ctx))
}

/// The wall clock in whole seconds, which is all a claim needs of it.
fn now(ctx: &Ctx) -> u64 {
    ctx.seams
        .clock
        .now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or_default()
}

/// What a claim said about whoever wrote it.
///
/// Every part is optional and every part is read back as text somebody else wrote.
/// A claim from a copy that recorded two lines, or from a run that did not finish
/// writing the third, still has to produce a sentence rather than a sentence with a
/// hole in it.
struct Holder {
    /// The process that wrote the claim, where it said which.
    pid: String,
    /// When that run started, where the claim said when.
    since: Option<u64>,
    /// What that run is doing, where the claim said what.
    doing: String,
    /// What may still run of it, where it was stopped.
    left: Vec<Survivor>,
}

/// Read back what the claim beside the settings says about whoever holds it.
async fn holder(ctx: &Ctx, path: &Path) -> Holder {
    holding(&ctx.seams.filesystem.read(path).await.unwrap_or_default())
}

/// What a claim, as written, says about whoever holds it.
fn holding(held: &str) -> Holder {
    let mut lines = held.lines();
    let pid = lines.next().unwrap_or_default().trim().to_owned();
    let since = lines
        .next()
        .and_then(|stamp| stamp.trim().parse::<u64>().ok());
    let doing = lines.next().unwrap_or_default().trim().to_owned();
    Holder {
        pid,
        since,
        doing,
        left: left::named(held),
    }
}

/// What is said to an operator who has just been put in a queue.
///
/// The one sentence the spec asks a second client to be shown: that something else is
/// in progress, and that this is waiting rather than stuck.
async fn meanwhile(ctx: &Ctx, path: &Path) -> String {
    let held = holder(ctx, path).await;
    if !held.left.is_empty() {
        return format!("{} — waiting for it to end", still_runs(&held));
    }
    format!(
        "{} is already working on this stack{} — waiting for it to finish",
        another(&held.pid),
        about(&held.doing)
    )
}

/// What a rehearsal says where another run holds the stack: what it answers with was read
/// beside work still going on, and the run it rehearses waits for that work.
async fn beside(ctx: &Ctx, path: &Path) -> String {
    let held = holder(ctx, path).await;
    if !held.left.is_empty() {
        return format!(
            "{} — what this rehearses would wait for it to end",
            still_runs(&held)
        );
    }
    format!(
        "{} is working on this stack{} — what this rehearses would wait for it to finish",
        another(&held.pid),
        about(&held.doing)
    )
}

/// That an operation was stopped, and what of it may still run.
fn still_runs(held: &Holder) -> String {
    format!(
        "an operation on this stack{} was stopped, and this may still run of it: {}",
        about(&held.doing),
        left::listed(&held.left)
    )
}

/// The refusal for a stack something of a stopped operation may still work on.
fn left_at_work(path: &Path, held: &Holder, waited: Duration) -> Problem {
    Problem::new(
        super::super::ALREADY_WORKING,
        still_runs(held),
        format!(
            "Something still working on the containers would undo what this was asked to do, so \
             this one waited {} for it to end and then stopped without doing anything.",
            counted(waited.as_secs(), "second")
        ),
        Remedy::new("End it on this machine or wait until it has ended, then try again"),
    )
    .with_detail(format!("The claim is at {}.", path.display()))
}

/// What to tell an operator whose turn never came.
///
/// The three facts that decide what they do next: what is in the way, how long it has
/// been going, and how long this run gave it before saying so. Without the last one a
/// refusal that arrived five minutes after the command reads as a hang that eventually
/// admitted it, rather than as a wait that ran out.
///
/// Every word is one any surface can show. Taking the stack from a run that is gone
/// is a flag of the command line, so that surface says it beside the remedy, and the
/// remedy here is the one every surface can offer.
async fn refusal(ctx: &Ctx, path: &Path, waited: Duration) -> Problem {
    let mut held = holder(ctx, path).await;
    if !held.left.is_empty() {
        held.left = ctx.seams.runner.standing(&held.left).await;
        return left_at_work(path, &held, waited);
    }

    Problem::new(
        super::super::ALREADY_WORKING,
        format!(
            "{} is still working on this stack{}",
            another(&held.pid),
            about(&held.doing)
        ),
        format!(
            "Two runs issuing Compose commands about the same containers leave the stack \
             in a state neither of them asked for, so this one waited {} for its turn and \
             then stopped without doing anything{}.",
            counted(waited.as_secs(), "second"),
            aged(ctx, held.since)
        ),
        Remedy::new("Wait for it to finish, then try again"),
    )
    .with_detail(format!(
        "The claim is at {}{}.",
        path.display(),
        written_by(&held.pid)
    ))
}

/// Whose work is in the way, in terms that are true of the reader.
///
/// The distinction is what a process id was being used for and never said: a claim
/// this very process wrote is another *client* of this server, which is two browser
/// tabs and nothing the operator can kill, while a claim from anywhere else is
/// another run of the program. A claim that did not say which reads as another run,
/// which is the way round that hands nobody a process id: the two things to do about
/// it — wait, or take it — are the same either way.
fn another(pid: &str) -> &'static str {
    if pid.parse::<u32>().ok() == Some(std::process::id()) {
        return "another client of this server";
    }
    "another lemonfiber run"
}

/// The operation in the way, where the claim said which.
fn about(doing: &str) -> String {
    if doing.is_empty() {
        return String::new();
    }
    format!(" ({doing})")
}

/// The process that wrote the claim, for the detail rather than for the sentence.
///
/// Kept, because the one question a process id genuinely answers — is that run still
/// there — is exactly the question somebody reaching for `--force` is asking.
fn written_by(pid: &str) -> String {
    if pid.is_empty() {
        return String::new();
    }
    format!(", written by process {pid}")
}

/// How long it has been going, where the claim said when it started.
///
/// A claim from the future is a clock that moved, not a run that has been going for a
/// negative time, so it is reported as no age at all rather than as nonsense.
fn aged(ctx: &Ctx, since: Option<u64>) -> String {
    let Some(seconds) = since.map(|since| now(ctx).saturating_sub(since)) else {
        return String::new();
    };
    format!(", {} after that one started", counted(seconds, "second"))
}

/// A count and its noun, agreeing.
fn counted(many: u64, noun: &str) -> String {
    let counted = usize::try_from(many).unwrap_or(usize::MAX);
    format!("{many} {noun}{}", s(counted))
}
