//! Carrying out what the manifest said, and reporting everything it could not.
//!
//! Two rules shape all of it.
//!
//! **Nothing is skipped quietly.** A container an engine would not remove, a path
//! the platform refused, an image something else took a hold of between the reading
//! and the removal — each is named with what the machine said and with the command
//! that finishes it. An operator who ran an uninstall and was told nothing believes
//! the machine is clean.
//!
//! **Nothing becomes somebody else.** Where a path cannot be removed for want of
//! permission, the path and the permission are reported and the run stops there. No
//! step here escalates, and none of the instructions handed back asks the operator to
//! escalate in order to remove lemonfiber's own files — a directory in your own home
//! that needs administrative rights to delete is a fault to understand rather than
//! one to overrule.

use std::path::{Path, PathBuf};

use crate::app::engine::{Claim, Clients, GO_AHEAD, drained};
use crate::app::hosting::jobs::{self, Job};
use crate::app::{Ctx, Waiting};
use crate::autostart::run::halted;
use crate::backup::run::spared;
use crate::error::codes::backup::NOTHING_TO_KEEP;
use crate::error::codes::gone::{NOT_BACKED_UP, NOT_MARKED, SERVICES_KEEP_FILES};
use crate::error::{Problem, Remedy, State};
use crate::model::{CarriedOver, StillGoing, Uncarried};
use crate::platform::Environment;
use crate::stack::compose::Action;
use crate::uninstall::{Backups, Left, Manifest, Removal, Sort, Tier};

/// What a removal is called where it holds the stack.
const REMOVAL: &str = "uninstall";

/// What one removal accumulated as it went.
#[derive(Default)]
struct Went {
    gone: Vec<String>,
    left: Vec<Left>,
    not_backed_up: bool,
    backups: Option<Backups>,
    still_going: Vec<StillGoing>,
}

impl Went {
    /// Record a step that worked, or the reason it did not with the way to finish it.
    fn step(&mut self, name: &str, by_hand: String, outcome: Result<(), String>) {
        match outcome {
            Ok(()) => self.gone.push(name.to_owned()),
            Err(why) => self.left.push(Left {
                name: name.to_owned(),
                why,
                by_hand,
            }),
        }
    }
}

/// Carry out the removal this manifest describes.
///
/// A tier that destroys configuration takes a backup first, and takes it here rather
/// than before the stop: a capture of a database a service is still writing is the one
/// thing a backup must never be, and every tier begins by stopping. So the order is
/// stop, capture, destroy — and a capture that fails stops the run with nothing removed,
/// which is the rule the staged update already keeps on its own way in. Where there is no
/// file to capture there is none to lose, and the removal goes on.
///
/// # Errors
///
/// Returns a [`Problem`] where a tier that destroys configuration could not have a
/// backup taken before it. Nothing has been removed when it does.
pub(super) async fn remove(
    ctx: &Ctx,
    tier: Tier,
    manifest: &Manifest,
    waiting: Waiting,
) -> Result<(Removal, Vec<StillGoing>, CarriedOver), Box<Problem>> {
    if waiting == Waiting::ForTheDownloads {
        drained(ctx, Clients::EVERY, &GO_AHEAD).await?;
    }

    let claim = crate::app::engine::claimed(ctx, REMOVAL).await?;
    let removed = removed(ctx, &claim, tier, manifest).await;
    crate::app::engine::released(claim).await;
    removed
}

/// Stop the stack and remove what this manifest describes, with the stack held from before
/// the stop to after the last file has gone. A tier that takes the files keeps every service
/// run on a schedule from running until they are copied and the jobs that go are off: the locks
/// that keep it lie among what goes after that. Any other stops what a stop reaches, and answers
/// with each run that went on.
async fn removed(
    ctx: &Ctx,
    claim: &Claim,
    tier: Tier,
    manifest: &Manifest,
) -> Result<(Removal, Vec<StillGoing>, CarriedOver), Box<Problem>> {
    let spared = match tier {
        Tier::Stop | Tier::Services => Vec::new(),
        Tier::Configuration | Tier::Media => crate::app::project::sparing::standing(ctx)?,
    };
    let over = match tier {
        Tier::Services => brought_along(ctx).await?,
        Tier::Stop | Tier::Configuration | Tier::Media => CarriedOver::default(),
    };
    let mut went = Went::default();
    let alone = backups(ctx).is_some_and(|left| left.alone);
    let rested = match tier {
        Tier::Stop | Tier::Services => None,
        Tier::Configuration | Tier::Media => {
            Some(crate::app::scheduled::rested(ctx, claim, REMOVAL, None).await?)
        }
    };
    if tier != Tier::Configuration {
        halted(ctx);
    }
    if !(alone && unheld(ctx).await) {
        stopping(ctx, claim, tier, &mut went).await;
    }
    match tier {
        Tier::Stop => {}
        Tier::Services => pulled(ctx, manifest, &mut went).await,
        Tier::Configuration | Tier::Media => {
            let copied = copied(ctx, claim, tier, alone).await;
            went.not_backed_up = !copied.inspect_err(|_| halted(ctx))?;
            if tier == Tier::Configuration {
                unhosted(ctx, &mut went).await;
            }
            drop(rested);
            paths(ctx, claim, (manifest, spared), alone, &mut went).await;
        }
    }

    let credentials = destroyed(manifest);
    let removal = if went.left.is_empty() {
        Removal::Complete {
            gone: went.gone,
            credentials,
            not_backed_up: went.not_backed_up,
            backups: went.backups,
        }
    } else {
        Removal::Partial {
            gone: went.gone,
            credentials,
            not_backed_up: went.not_backed_up,
            backups: went.backups,
            left: went.left,
        }
    };
    Ok((removal, went.still_going, over))
}

/// Carry over what the services keep in volumes nobody named, since only the containers this
/// tier takes away point to it. Only named where the operator said that they stay there, and nothing
/// where the engine cannot be reached: no container goes then.
///
/// # Errors
///
/// Where the files of a service could not be carried over. Nothing has been removed then, and
/// what ran runs again.
async fn brought_along(ctx: &Ctx) -> Result<CarriedOver, Box<Problem>> {
    let Ok(listed) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return Ok(CarriedOver {
            unasked: true,
            ..CarriedOver::default()
        });
    };
    let mut services: Vec<String> = listed
        .into_iter()
        .filter(|one| !one.one_off)
        .map(|one| one.service)
        .collect();
    services.sort();
    services.dedup();
    if ctx.carrying.lets_be() {
        return Ok(crate::app::project::left(ctx, &services).await);
    }
    let mounts = |service: &str| crate::app::project::mounted(ctx, service);
    let ran = crate::app::project::living(ctx, &services).await;
    let over = match crate::app::project::into_their_trees(ctx, &services, &mounts).await {
        Ok(over) => over,
        Err(refused) => {
            crate::app::project::started_again(ctx, ran).await;
            return Err(Box::new(not_carried(&refused)));
        }
    };
    ctx.carrying.let_be();
    Ok(over)
}

/// The refusal for a removal that would lose sight of the files of a service.
fn not_carried(refused: &Uncarried) -> Problem {
    Problem::new(
        SERVICES_KEEP_FILES,
        format!("The files {} keeps could not come along", refused.service),
        format!(
            "Nothing has been removed. {} keeps files in a Docker volume without a name, and \
             taking its container away would lose sight of them.",
            refused.service
        ),
        Remedy::new(refused.remedy.clone()),
    )
    .or_try(
        Remedy::new("Leave the files where they are, in a volume only Docker lists")
            .with_detail("lemonfiber uninstall services --confirm --leave-volumes"),
    )
    .with_detail(refused.why.clone())
    .in_state(State::Actionable)
}

/// Take the backup that comes before a removal, unless the backups are all there is, and note
/// the newest one for a new install where the settings go: whether what there was to copy is
/// copied.
async fn copied(ctx: &Ctx, claim: &Claim, tier: Tier, alone: bool) -> Result<bool, Box<Problem>> {
    let copied = alone || captured(ctx, claim).await?;
    if tier == Tier::Configuration {
        newest_noted(ctx)?;
    }
    Ok(copied)
}

/// What the jobs are called where none of them could be read.
const JOBS: &str = "the jobs this machine keeps running for lemonfiber";

/// The command that says which jobs this machine keeps running.
const LISTED: &str = "lemonfiber hosting";

/// Take each job this installation put on this machine off it. Read again here and not from
/// the manifest: one may have been installed while this run waited for the stack.
async fn unhosted(ctx: &Ctx, went: &mut Went) {
    let standing = match jobs::standing(ctx).await {
        Ok(standing) => standing,
        Err(why) => return went.step(JOBS, LISTED.to_owned(), Err(why)),
    };
    for job in standing.into_iter().filter(Job::ours) {
        let outcome = jobs::taken_off(ctx, &job.name).await;
        went.step(&job.name, job.by_hand(), outcome);
    }
}

/// Take the backup that comes before a removal: whether there was a file of the
/// configuration to copy.
async fn captured(ctx: &Ctx, claim: &Claim) -> Result<bool, Box<Problem>> {
    match crate::backup::run::behind(ctx, claim, None).await {
        Ok(_) => Ok(true),
        Err(problem) if problem.code == NOTHING_TO_KEEP => Ok(false),
        Err(problem) => Err(Box::new(not_backed_up(&problem.summary))),
    }
}

/// Note the newest backup there is as one a new install leaves when it prunes its own.
fn newest_noted(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let newest = backups(ctx).and_then(|left| Some((left.newest_name()?, left.at)));
    let Some((name, at)) = newest else {
        return Ok(());
    };
    let at = Path::new(&at);
    spared::note(at, &name)
        .map_err(|error| Box::new(not_marked(&at.join(&name), &error.to_string())))
}

/// The refusal for a removal whose backup was made and could not be marked as one to keep.
fn not_marked(backup: &Path, why: &str) -> Problem {
    Problem::new(
        NOT_MARKED,
        "The backup could not be marked as the one to keep",
        format!(
            "Nothing has been removed. The newest backup is at {}, and stays there. A new install \
             would prune it with its own, because it could not be marked: {why}. What was stopped \
             for the removal stays stopped.",
            backup.display()
        ),
        Remedy::new("Make that directory writable, then ask for the removal again"),
    )
    .or_try(Remedy::new("To keep everything instead, start the stack").with_detail("lemonfiber up"))
    .in_state(State::Actionable)
}

/// Whether the engine says it holds no container of this project.
async fn unheld(ctx: &Ctx) -> bool {
    let held = ctx.seams.engine.list(&ctx.settings.project).await;
    held.is_ok_and(|containers| containers.is_empty())
}

/// The refusal for a removal whose backup would not be taken.
///
/// Carrying the reason the capture gave rather than restating it: a stack that is still
/// running, a disk with no room and a machine with nowhere to keep an archive are three
/// different things to go and do, and only the capture knows which of them it met.
fn not_backed_up(cause: &str) -> Problem {
    Problem::new(
        NOT_BACKED_UP,
        "The backup that comes before a removal could not be taken",
        format!(
            "Nothing has been removed. What this destroys cannot be made again, so it is \
             taken behind a backup or not at all — and the backup did not happen: {cause}. What \
             was stopped for it stays stopped."
        ),
        Remedy::new("Deal with what stopped the backup, then ask for the removal again"),
    )
    .or_try(Remedy::new("To keep everything instead, start the stack").with_detail("lemonfiber up"))
    .in_state(State::Actionable)
}

/// The credentials this removal destroyed, named rather than left to be inferred.
///
/// Read off the manifest's own lines, so what is said to have been destroyed is what
/// was said would be. A secret that was kept rather than taken is not one that has
/// gone, and saying it had would be the reassurance this exists to avoid.
fn destroyed(manifest: &Manifest) -> Vec<String> {
    manifest
        .items
        .iter()
        .filter(|item| item.secret && item.goes())
        .map(|item| item.name.clone())
        .collect()
}

/// Stop the services, whatever else this tier does.
///
/// Every tier begins here. A service still writing its database while its directory
/// goes is exactly the corruption a backup exists to undo, and one still holding a
/// container while its image is removed is a removal the engine refuses — so the
/// stop is part of the removal rather than something the operator is told to do
/// first.
///
/// The tier that removes the containers stops them by removing them, which is the
/// same Compose invocation and one step rather than two.
async fn stopping(ctx: &Ctx, claim: &Claim, tier: Tier, went: &mut Went) {
    let action = if tier == Tier::Services {
        Action::Down
    } else {
        Action::Stop(Vec::new())
    };
    let name = if tier == Tier::Services {
        "the containers and the network they were on"
    } else {
        "the running services"
    };

    // Read off what Compose exited with rather than off the call having returned.
    // A lifecycle command answers with a report whichever way the process went, so a
    // stop that failed and one that worked are the same `Ok` here — and a removal
    // that read the first as the second would carry on removing a running service's
    // files.
    let failed = match crate::app::engine::within(ctx, claim, &action).await {
        Err(problem) => Some(problem.summary.clone()),
        Ok(report) => {
            went.still_going = report.still_going;
            (report.status.unwrap_or_default() != 0)
                .then(|| format!("docker compose {} did not succeed", action.name()))
        }
    };
    let outcome = match failed {
        Some(why) => Err(format!("{why}; {}", still(ctx).await)),
        None => Ok(()),
    };
    went.step(
        name,
        format!(
            "docker compose --project-name {} {}",
            ctx.settings.project,
            action.name()
        ),
        outcome,
    );
}

/// What still runs after a stop that did not work.
async fn still(ctx: &Ctx) -> String {
    match crate::stored::run::running(ctx).await {
        None => "the container engine does not say what still runs".to_owned(),
        Some(names) if names.is_empty() => "nothing of the stack still runs".to_owned(),
        Some(names) => format!("still running: {}", names.join(", ")),
    }
}

/// Remove the images the manifest said would go.
///
/// Only those. An image another project is standing on is on the list as kept, and
/// asking the engine to remove it would either fail or take that project's stack
/// down — which is why the decision is made where it can be read rather than here.
async fn pulled(ctx: &Ctx, manifest: &Manifest, went: &mut Went) {
    for item in manifest
        .items
        .iter()
        .filter(|item| item.sort == Sort::Image && item.goes())
    {
        let argv = vec![
            "docker".to_owned(),
            "image".to_owned(),
            "rm".to_owned(),
            item.name.clone(),
        ];
        let outcome = ran(ctx, &argv).await;
        went.step(&item.name, argv.join(" "), outcome);
    }
}

/// Run one program and turn what it said into an outcome.
///
/// A non-zero exit keeps whatever the program wrote, because that sentence is what
/// the operator needs in order to finish the step by hand.
async fn ran(ctx: &Ctx, argv: &[String]) -> Result<(), String> {
    match ctx.seams.runner.run(argv).await {
        Ok(output) if output.status == Some(0) => Ok(()),
        Ok(output) => Err(said(&output)),
        Err(failure) => Err(failure.to_string()),
    }
}

/// What a program that failed said, or the fact that it said nothing.
fn said(output: &crate::ports::process::Output) -> String {
    let spoken = output.stderr.trim();
    if spoken.is_empty() {
        return format!("it exited {:?} and said nothing", output.status);
    }
    spoken.to_owned()
}

/// Remove the paths the manifest said would go.
///
/// One attempt per tree. A manifest names the directory that is removed *and* each
/// thing inside it, because an operator is owed both — and asking the platform to
/// remove a file inside a directory that has just gone would report nineteen
/// failures about one removal that worked. So anything beneath a path already
/// attempted shares that path's outcome and is not asked about again.
///
/// The data location itself is on the list only where everything beneath it is the
/// stack's, so a tree with anything of the operator's in it is removed directory by
/// directory or not at all.
///
/// Where the backups are `alone`, lemonfiber's own two directories hold nothing to name as
/// gone, and are taken without a word: this run's lock has made one of them again.
async fn paths(
    ctx: &Ctx,
    claim: &Claim,
    (manifest, spared): (&Manifest, Vec<PathBuf>),
    alone: bool,
    went: &mut Went,
) {
    went.backups = backups(ctx).filter(|left| left.bytes > 0);
    let mut kept = spared;
    if !kept.is_empty() {
        kept.extend(crate::app::project::sparing::kept_at(ctx));
    }
    let backups = went.backups.as_ref();
    kept.extend(backups.map(|left| PathBuf::from(&left.at)));
    let mut attempted: Vec<PathBuf> = Vec::new();
    for item in manifest
        .items
        .iter()
        .filter(|item| item.sort == Sort::Path && item.goes())
    {
        let at = Path::new(&item.name);
        if attempted.iter().any(|tree| at.starts_with(tree)) {
            continue;
        }
        attempted.push(at.to_path_buf());
    }
    let bare = ctx
        .archives
        .as_ref()
        .filter(|_| alone)
        .map(|archives| [archives.paths.config_dir(), archives.paths.data_dir()])
        .map_or_else(Vec::new, |own| own.map(Path::to_path_buf).to_vec());
    attempted.retain(|at| !bare.contains(at));
    attempted.extend(bare.iter().cloned());
    for (at, outcome) in crate::app::engine::erased(ctx, claim, attempted, &kept).await {
        if outcome.is_ok() && bare.contains(&at) {
            continue;
        }
        went.step(
            &but_for(&at, &kept),
            by_hand(ctx.environment, &at),
            outcome.map_err(|fault| fault.message),
        );
    }
}

/// The backups there are now, where this run knows where it keeps them.
pub(crate) fn backups(ctx: &Ctx) -> Option<Backups> {
    let paths = &ctx.archives.as_ref()?.paths;
    let by_hand = by_hand(ctx.environment, &paths.backups());
    Some(Backups::standing(paths, by_hand))
}

/// What a removal of `at` took, where it left `kept` in it.
fn but_for(at: &Path, kept: &[PathBuf]) -> String {
    let within: Vec<String> = kept
        .iter()
        .filter(|kept| kept.starts_with(at))
        .map(|kept| kept.display().to_string())
        .collect();
    if within.is_empty() {
        return at.display().to_string();
    }
    format!("{}, but for {}", at.display(), within.join(", "))
}

/// How to remove a path by hand on this platform.
///
/// Never with elevated rights. A directory lemonfiber wrote is one the account that
/// ran lemonfiber owns, and a permission error on it means something else is true —
/// a different account created it, or the volume is mounted read-only — which
/// escalating would paper over rather than fix.
fn by_hand(environment: Environment, at: &Path) -> String {
    match environment {
        Environment::Windows => format!(
            "Remove-Item -Recurse -Force {} — as the account that owns it",
            crate::shell::powershell(&at.display().to_string())
        ),
        Environment::MacOs
        | Environment::LinuxNative
        | Environment::LinuxDesktop
        | Environment::Unsupported => {
            format!(
                "rm -rf {} — as the account that owns it",
                crate::shell::posix(&at.display().to_string())
            )
        }
    }
}

#[cfg(test)]
mod tests;
