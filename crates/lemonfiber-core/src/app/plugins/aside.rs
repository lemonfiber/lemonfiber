//! The version of a plugin an update takes off, kept whole so it can come back.
//!
//! Its record, everything it shipped, which of its parts lemonfiber held as claimed, the
//! keyed fingerprint of each credential of its services, and a copy of what each service
//! keeps that the update moves to another image or drops ([`state`]). One version is kept
//! for each plugin, in a directory of lemonfiber's own that no backup copies.
//!
//! While an update runs, what it keeps stands under a name of its own, so the version kept
//! before it stays until the update holds. That directory is made before anything stops, and
//! what describes the version is written into it last, once all of it is on the disk: a
//! directory holding that file is one whose update began writing. An update holds the stack
//! while it runs, so one found by an act that holds it was cut off ([`mending`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};

use crate::app::putting_back::{Left, Reversal};
use crate::app::{record, Ctx};
use crate::config::store::{self, Failure};
use crate::error::Problem;
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::plugin::{Installed, Placed, Register, Restored};

mod departing;
mod expiring;
mod mending;
mod overtaken;
mod refused;
mod returning;
mod since;
mod state;
mod withdrawing;

pub(super) use departing::{forgotten, leaving};
pub(crate) use expiring::swept;
pub(crate) use mending::{halfway, mended, mended_under, unmended, Unmended};
pub use overtaken::SetAside;
pub(crate) use overtaken::{left_aside, overtaken, still_kept};
pub(super) use refused::unkept;
pub(super) use returning::{
    captured_since, earlier, given_back, one_change_away, only_held_in_data, readable, Returning,
};
pub(super) use since::{came_on, taken_back, Since};
pub(super) use withdrawing::is_noted;
pub(crate) use withdrawing::{stays, withdrawn};

/// What the directory an update keeps the version it takes off in ends with, after the
/// plugin's id, until the update holds.
const COMING: &str = ".coming";

/// What stands between a plugin's id and the moment something kept of it was moved out of the
/// way of every later act.
const LEFT: &str = ".left-";

/// What describes the version kept.
const ABOUT: &str = "about.json";

/// Everything the version kept shipped.
const SHIPPED: &str = "shipped";

/// The copies of what its services keep.
const STATE: &str = "state";

/// What the copy of one service ends with.
const COPY: &str = "tar.gz";

/// The version of a plugin an update took off, and the one it brought.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Aside {
    /// The stamp the update is journalled under.
    pub(crate) stamp: Instant,
    /// The version kept, as it was recorded.
    pub(crate) was: Installed,
    /// The version the update brought.
    pub(crate) to: Installed,
    /// Each service of the version kept that lemonfiber held as claimed under it.
    pub(crate) claimed: Vec<String>,
    /// The keyed fingerprint of each credential lemonfiber held for its services, by name.
    pub(crate) credentials: BTreeMap<String, String>,
    /// Each household member removed since that copy was made, by the identity the service
    /// that holds the accounts knows them by.
    pub(crate) withdrawn: Vec<String>,
    /// Each service that leads the household on, stopped until the undo of an update holds or
    /// is turned back.
    pub(crate) shut: Vec<String>,
    /// Each service what it keeps was copied of, with each of its trees that held a file;
    /// one not named held none, or was not there.
    pub(crate) state: BTreeMap<String, Vec<String>>,
}

/// Say on the disk that an update of `plugin` begins, before anything of it stops, so the
/// next act finds it wherever it is cut off.
///
/// # Errors
///
/// Where nothing can be kept here, or an update that was cut off before this one still keeps
/// what describes its version, which may be the only copy of that version's data.
pub(super) fn begun(ctx: &Ctx, plugin: &str) -> Result<(), Box<Problem>> {
    let at = coming(ctx, plugin).ok_or_else(nowhere)?;
    if at.join(ABOUT).try_exists().unwrap_or(true) {
        return Err(Box::new(refused::unsettled(plugin)));
    }
    let _ = std::fs::remove_dir_all(&at);
    Ok(made(&at)?)
}

/// Make the directory `at`, which its owner alone may read.
///
/// # Errors
///
/// Where it could not be.
fn made(at: &Path) -> Result<(), Failure> {
    lemonfiber_platform::fs::private_directory(at, true).map_err(|why| unwritten(at, &why))
}

/// The moment an update that begins now is journalled under: now, or the first second after
/// it that no change on the record holds.
pub(super) fn moment(ctx: &Ctx) -> Instant {
    let journal = crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok());
    let taken: std::collections::BTreeSet<Instant> = journal
        .iter()
        .flat_map(crate::journal::Journal::changes)
        .map(|change| change.at)
        .collect();
    let mut at = ctx.stamp();
    while taken.contains(&at) {
        at = at.later(1);
    }
    at
}

/// What an update is refused with on a machine lemonfiber keeps nothing of its own on.
fn nowhere() -> Box<Problem> {
    Failure::Nowhere.into()
}

/// The failure for `at`, which would not take what was written there.
fn unwritten(at: &Path, why: &std::io::Error) -> Failure {
    Failure::NotWritten {
        path: at.to_path_buf(),
        reason: why.to_string(),
    }
}

/// Flush the directory `at` and every one beneath it to the disk, so what was written into
/// them survives a power cut.
///
/// # Errors
///
/// Where one could not be read or flushed.
fn flushed(at: &Path) -> Result<(), Failure> {
    for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            flushed(&entry.path())?;
        }
    }
    synced(at)
}

/// Flush the directory `at` alone.
///
/// # Errors
///
/// Where it could not be.
fn synced(at: &Path) -> Result<(), Failure> {
    lemonfiber_platform::fs::sync_directory(at).map_err(|why| unwritten(at, &why))
}

/// Where the version kept of each plugin is.
fn root(ctx: &Ctx) -> Option<PathBuf> {
    crate::app::targets::layout(ctx).map(|paths| paths.earlier())
}

/// Where an update of `plugin` that has not held yet keeps the version it takes off.
fn coming(ctx: &Ctx, plugin: &str) -> Option<PathBuf> {
    root(ctx).map(|root| root.join(format!("{plugin}{COMING}")))
}

/// Where the copy of `service` lies in the version kept at `kept`.
fn copy_of(kept: &Path, service: &str) -> PathBuf {
    kept.join(STATE).join(format!("{service}.{COPY}"))
}

/// Each service of `was` whose image `to` changes, or which it drops: the ones whose own
/// files a newer release may have written over by the time `was` comes back.
fn moved<'a>(was: &'a Installed, to: &Installed) -> Vec<&'a Placed> {
    let stays = |placed: &Placed| {
        to.services.iter().any(|one| {
            one.service == placed.service
                && one.image == placed.image
                && one.digest == placed.digest
        })
    };
    was.services.iter().filter(|one| !stays(one)).collect()
}

/// Where what is moved out of the way of `plugin` now goes: a name nothing holds yet.
fn left_for(ctx: &Ctx, plugin: &str) -> Option<PathBuf> {
    let root = root(ctx)?;
    let mut at = ctx.stamp();
    loop {
        let into = root.join(format!("{plugin}{LEFT}{}", at.seconds()));
        if into.symlink_metadata().is_err() {
            return Some(into);
        }
        at = at.later(1);
    }
}

/// Keep `was`, whose containers are off and which the update stamped `stamp` replaces with
/// `to`, whole, before anything of it is written over, and what each service of `to` named in
/// `over` holds, which the stack ran itself until it was stopped for this.
///
/// # Errors
///
/// Where any of it could not be kept, with nothing of it left behind.
pub(super) async fn kept(
    ctx: &Ctx,
    versions: (&Installed, &Installed),
    (stack, over): (&Path, &[String]),
    stamp: Instant,
) -> Result<Aside, Box<Problem>> {
    let into = coming(ctx, &versions.0.plugin).ok_or_else(nowhere)?;
    let made = filled(ctx, versions, (stack, over), (&into, stamp)).await;
    if made.is_err() {
        let _ = tokio::fs::remove_dir_all(&into).await;
    }
    made
}

/// [`kept`], into the directory `into`.
async fn filled(
    ctx: &Ctx,
    (was, to): (&Installed, &Installed),
    (stack, over): (&Path, &[String]),
    (into, stamp): (&Path, Instant),
) -> Result<Aside, Box<Problem>> {
    let mut state = BTreeMap::new();
    let over = to.services.iter().filter(|one| over.contains(&one.service));
    for placed in moved(was, to).into_iter().chain(over) {
        let copy = copy_of(into, &placed.service);
        let held = state::out(ctx, stack, placed, (&copy, stamp)).await?;
        state.insert(placed.service.clone(), held);
    }
    let shipped = super::kept::root(ctx, &was.plugin).unwrap_or_default();
    copied(&shipped, &into.join(SHIPPED))?;
    withdrawing::begun(into)?;
    let aside = Aside {
        stamp,
        was: was.clone(),
        to: to.clone(),
        claimed: crate::seed::run::owning::claimed_under(ctx, was),
        credentials: credentials(ctx, was)?,
        state,
        withdrawn: Vec::new(),
        shut: Vec::new(),
    };
    flushed(into)?;
    synced(crate::within::directory_of(into))?;
    record::keep(Some(&into.join(ABOUT)), &aside)?;
    synced(into)?;
    Ok(aside)
}

/// The keyed fingerprint of each credential the secret store holds for `was`'s services: the
/// ones in its namespace and the ones named for what its services provide.
///
/// # Errors
///
/// Where the secret store or the stack's manifest, which numbers those names, cannot be read.
fn credentials(ctx: &Ctx, was: &Installed) -> Result<BTreeMap<String, String>, Box<Problem>> {
    let stack = super::writing::stack_manifest(ctx)?;
    let named = crate::wiring::Fillers::of(
        &stack,
        super::read_or_empty(ctx).installed(),
        &crate::app::targets::chosen_fillers(ctx),
        None,
    )
    .numbered(crate::app::targets::ordinals(ctx))
    .kept_for(&was.plugin);
    let secrets = crate::settings::Stores::read(ctx)?.secrets;
    let its_own = |name: &str| {
        crate::settings::in_namespace(name, &was.plugin) || named.iter().any(|one| one == name)
    };
    Ok(secrets
        .names()
        .filter(|name| its_own(name))
        .filter_map(|name| Some((name.to_owned(), secrets.fingerprint(name)?)))
        .collect())
}

/// Copy every file and directory beneath `from` into `into`, each readable by its owner
/// alone and a link left out; nothing where `from` is not there.
///
/// # Errors
///
/// Where one could not be read or written.
fn copied(from: &Path, into: &Path) -> Result<(), Failure> {
    let unread = |why: std::io::Error| Failure::Unreadable {
        path: from.to_path_buf(),
        reason: why.to_string(),
    };
    let entries = from.exists().then(|| std::fs::read_dir(from));
    for entry in entries.transpose().map_err(unread)?.into_iter().flatten() {
        let entry = entry.map_err(unread)?;
        let kind = entry.file_type().map_err(unread)?;
        let to = into.join(entry.file_name());
        if kind.is_dir() {
            copied(&entry.path(), &to)?;
        } else if kind.is_file() {
            store::write_bytes(&to, &std::fs::read(entry.path()).map_err(unread)?)?;
        }
    }
    Ok(())
}

/// Write to the journal that the update of `aside` replaced one version with the other, where
/// it does not say so yet: only once the record names the version that came on.
///
/// # Errors
///
/// Where the journal has nowhere to go or cannot be written.
pub(super) fn journalled(ctx: &Ctx, aside: &Aside) -> Result<(), Box<Problem>> {
    let change = Change {
        at: aside.stamp,
        operation: crate::plugin::owner(&aside.was.plugin),
        target: aside.was.plugin.clone(),
        kind: Kind::Updated {
            previous: aside.was.version.clone(),
            current: aside.to.version.clone(),
        },
    };
    let paths = crate::app::targets::layout(ctx).ok_or_else(nowhere)?;
    let journal = paths.journal();
    if !crate::app::recover::journal_at(&journal)?
        .changes()
        .contains(&change)
    {
        crate::app::recover::journalled(&journal, std::slice::from_ref(&change))?;
    }
    Ok(())
}

/// The update of `aside` held: what it kept takes the place of the version kept before it,
/// or goes at once where the operator keeps none. What cannot take that place stays where it
/// is, for the next act to finish.
pub(super) fn held(ctx: &Ctx, aside: &Aside) {
    let plugin = &aside.was.plugin;
    let days = crate::settings::plugin_undo_days(ctx);
    if let Some((from, into)) = coming(ctx, plugin).zip(root(ctx).map(|root| root.join(plugin))) {
        expiring::gone(ctx, &into, Some(&aside.was));
        if days == Some(0) {
            expiring::gone(ctx, &from, None);
        }
        let _ = std::fs::rename(&from, into);
    }
}

/// Note with the version `aside` keeps that `shut` is about to stop, so whatever ends the undo
/// starts it again, a later command included.
///
/// # Errors
///
/// Where it could not be written.
pub(super) fn shutting(ctx: &Ctx, aside: &Aside, shut: &[String]) -> Result<(), Box<Problem>> {
    let noted = Aside {
        shut: shut.to_vec(),
        ..aside.clone()
    };
    let about = coming(ctx, &aside.was.plugin).map(|at| at.join(ABOUT));
    record::keep(about.as_deref(), &noted)
}

/// Take away what an update of `plugin` kept, the version it was to replace being on.
pub(super) fn dropped(ctx: &Ctx, plugin: &str) {
    unlaid(ctx);
    let _ = coming(ctx, plugin).map(std::fs::remove_dir_all);
}

/// Take away what an undo that was cut off started a service from where only this machine may
/// reach it.
fn unlaid(ctx: &Ctx) {
    let stack = crate::app::project::directory(ctx);
    let _ = stack.map(|stack| super::updating::unlaid(&stack));
}

/// Take `aside`'s new version off and put the version kept back on with its data, `names`
/// being what the record held before the update, which it holds again: what went back, and
/// what of the version kept is on. What was kept goes once all of it is back, and otherwise
/// stays for the next act to try again. What the new version stored goes, or is kept where
/// nothing puts it back, as `since` says.
pub(super) fn put_back<'a>(
    ctx: &'a Ctx,
    aside: &'a Aside,
    names: &'a Register,
    (stack, since): (&'a Path, Since),
) -> BoxFuture<'a, (Reversal, Restored)> {
    Box::pin(on_again(ctx, aside, names, (stack, since)))
}

/// [`put_back`], step by step. No service starts before what it keeps is back.
async fn on_again(
    ctx: &Ctx,
    aside: &Aside,
    names: &Register,
    (stack, since): (&Path, Since),
) -> (Reversal, Restored) {
    let was = &aside.was;
    if let Some(left) = unnamed(ctx, aside, names) {
        return (left, missing(was));
    }
    let mut back =
        super::unupdated(ctx, (&aside.to, was, &aside.claimed), stack, aside.stamp).await;
    let stands = super::reversing::stands(&back, &was.plugin) && !aside.state.is_empty();
    let unreturned = if stands {
        Vec::new()
    } else {
        let unsaved = since::settled(ctx, aside, (stack, since)).await;
        let mut missing = returned(ctx, aside, stack).await;
        if let Some(unsaved) = unsaved {
            unsaved.settled(ctx, aside, &missing).await;
        }
        missing.extend(reshipped(ctx, aside));
        missing
    };
    let whole = !stands && unreturned.is_empty();
    back.left.extend(unreturned);
    back.noted.extend(super::granting::keys::wanting(ctx, was));
    let restored = if whole {
        super::updating::restored(ctx, (was, names.installed()), stack, aside.stamp).await
    } else {
        missing(was)
    };
    if whole || !holds_the_stacks(aside) {
        back.left
            .extend(super::bringing_back::brought_back(ctx, &aside.to, Some(was)).await);
    }
    if !whole {
        return (back, restored);
    }
    if restored.placed {
        dropped(ctx, &was.plugin);
    } else {
        back.left.push(Left {
            target: was.plugin.clone(),
            because: format!(
                "version {} was not put in place, or another image ran for it than its own, so \
                 nothing of it runs",
                was.version
            ),
        });
    }
    (back, restored)
}

/// Whether `aside` keeps the data of a service the stack runs itself where the version kept is
/// on, which may start on no other.
pub(super) fn holds_the_stacks(aside: &Aside) -> bool {
    let mut kept = aside.state.keys();
    kept.any(|one| aside.was.services.iter().all(|own| own.service != *one))
}

/// `was`, not on the machine again.
fn missing(was: &Installed) -> Restored {
    Restored {
        version: was.version.clone(),
        placed: false,
        running: false,
    }
}

/// Have the record hold `names` again, before anything of the newer version is taken off, so
/// it never names a version that is gone: where it could not be written, what stays as it is
/// for it.
fn unnamed(ctx: &Ctx, aside: &Aside, names: &Register) -> Option<Reversal> {
    if super::read(ctx).is_ok_and(|now| now == *names) {
        return None;
    }
    let why = record::keep(super::kept_at(ctx).as_deref(), names).err()?;
    Some(Reversal {
        left: vec![Left {
            target: aside.was.plugin.clone(),
            because: format!(
                "it stays at {}, which the record of what is installed names, since that could \
                 not be written: {}",
                aside.to.version, why.meaning
            ),
        }],
        ..Reversal::default()
    })
}

/// Put back what `aside` kept of what its services keep: each that could not be, with why.
async fn returned(ctx: &Ctx, aside: &Aside, stack: &Path) -> Vec<Left> {
    let kept = coming(ctx, &aside.was.plugin).unwrap_or_default();
    let mut missing = Vec::new();
    for (service, held) in &aside.state {
        let copy = copy_of(&kept, service);
        if let Err(why) = state::back(ctx, stack, (service, held), &copy).await {
            missing.push(Left {
                target: service.clone(),
                because: format!("its data from before the update could not be put back: {why}"),
            });
        }
    }
    missing
}

/// Put back what `aside` kept of what its plugin shipped: why it could not be, where it was not.
fn reshipped(ctx: &Ctx, aside: &Aside) -> Option<Left> {
    let kept = coming(ctx, &aside.was.plugin).unwrap_or_default();
    let shipped = super::kept::root(ctx, &aside.was.plugin).unwrap_or_default();
    let back = replaced(&kept.join(SHIPPED), &shipped);
    back.err().map(|why| Left {
        target: aside.was.plugin.clone(),
        because: format!("what it shipped could not be put back: {why}"),
    })
}

/// Copy everything beneath `from` into `into`, in place of what is there.
///
/// # Errors
///
/// Where what is there could not be taken away, or anything not be copied.
fn replaced(from: &Path, into: &Path) -> Result<(), Failure> {
    gone(into).map_err(|why| unwritten(into, &why))?;
    copied(from, into)
}

/// Take the directory `at` away, where it is there.
///
/// # Errors
///
/// Where it could not be.
fn gone(at: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(at) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
