//! An update that was cut off, put back by the next act.

use std::path::{Path, PathBuf};

use futures_util::future::{BoxFuture, OptionFuture};

use crate::app::engine::{self, Claim};
use crate::app::plugins::holding::quiet;
use crate::app::plugins::updating::{finished, opened};
use crate::app::{record, Ctx};
use crate::error::Problem;
use crate::plugin::{Installed, Register};
use crate::seed::run::owning;

use super::refused::{cut_off, half_way, left, unbegun, unfinished, unrecorded};
use super::{departing, dropped, held, journalled, put_back, Aside, Since, ABOUT, COMING};

/// What putting an update that was cut off back is called where it holds the stack.
const MENDING: &str = "plugin update";

/// A plugin whose update was cut off, and which could not be put back.
#[derive(Debug)]
pub(crate) struct Unmended {
    /// Each service the record names of it, and each that leads the household to it which an
    /// undo stopped.
    pub(crate) services: Vec<String>,
    /// Why it could not be.
    pub(crate) why: Box<Problem>,
}

/// Put back each version an update that was cut off took off, with its data, or finish the
/// update where the record already names the version it brought: each plugin it could not be
/// done for. Nothing where none was cut off, or on a run that only says what it would do; an
/// update that runs still is waited for.
///
/// # Errors
///
/// Where another act holds the stack longer than this waits.
pub(crate) fn unmended(ctx: &Ctx) -> BoxFuture<'_, Result<Vec<Unmended>, Box<Problem>>> {
    Box::pin(all_settled(ctx))
}

/// [`unmended`], as the refusal of the act it stands in the way of.
///
/// # Errors
///
/// As [`unmended`], and where one could not be put back, naming its plugin and what stands in
/// the way.
pub(crate) async fn mended(ctx: &Ctx) -> Result<(), Box<Problem>> {
    first(unmended(ctx).await?)
}

/// [`mended`], for an act that holds the stack.
///
/// # Errors
///
/// Where one could not be put back, naming its plugin and what stands in the way.
pub(crate) async fn mended_under(ctx: &Ctx, claim: &Claim) -> Result<(), Box<Problem>> {
    first(settling(ctx, claim).await)
}

/// The first of `unmended`, as a refusal.
fn first(unmended: Vec<Unmended>) -> Result<(), Box<Problem>> {
    let first = unmended.into_iter().next();
    first.map_or(Ok(()), |one| Err(one.why))
}

/// [`unmended`], holding the stack where any update began.
async fn all_settled(ctx: &Ctx) -> Result<Vec<Unmended>, Box<Problem>> {
    if ctx.dry_run || begun(ctx).is_empty() {
        return Ok(Vec::new());
    }
    let claim = engine::claimed(ctx, MENDING).await?;
    let unmended = settling(ctx, &claim).await;
    engine::released(claim).await;
    Ok(unmended)
}

/// Take away what a copy that was cut off left in the engine, then settle each update that was,
/// in turn, with the stack held: each that could not be.
fn settling<'a>(ctx: &'a Ctx, claim: &'a Claim) -> BoxFuture<'a, Vec<Unmended>> {
    Box::pin(async move {
        let mut unmended = Vec::new();
        if ctx.dry_run {
            return unmended;
        }
        let _ = ctx.seams.trees.swept(&ctx.settings.project).await;
        let begun = begun(ctx);
        for at in begun {
            if let Err(why) = one_settled(ctx, claim, &at).await {
                unmended.push(Unmended {
                    services: services(ctx, &at),
                    why,
                });
            }
        }
        unmended
    })
}

/// Settle the update that began at `at`.
///
/// # Errors
///
/// Where what it kept cannot be read, or [`settled`] does not hold.
async fn one_settled(ctx: &Ctx, claim: &Claim, at: &Path) -> Result<(), Box<Problem>> {
    if let Some(aside) = record::read::<Option<Aside>>(Some(&at.join(ABOUT)))? {
        return settled(ctx, claim, &aside).await;
    }
    let plugin = plugin_of(at);
    dropped(ctx, &plugin);
    ctx.narrator.say(&unbegun(&plugin)).await;
    Ok(())
}

/// Say of each update that was cut off, and whose version is not back yet, that a backup made
/// now holds its data as it stands.
pub(crate) async fn halfway(ctx: &Ctx) {
    let kept = |at: PathBuf| record::kept::<Option<Aside>>(Some(&at.join(ABOUT)));
    for aside in begun(ctx).into_iter().filter_map(kept) {
        ctx.narrator.say(&half_way(&aside)).await;
    }
}

/// The directory of each update that has not held.
pub(super) fn begun(ctx: &Ctx) -> Vec<PathBuf> {
    super::root(ctx)
        .and_then(|root| std::fs::read_dir(root).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|one| one.file_name().to_string_lossy().ends_with(COMING))
        .map(|one| one.path())
        .collect()
}

/// The plugin whose update began at `at`.
pub(super) fn plugin_of(at: &Path) -> String {
    let name = at.file_name().unwrap_or_default().to_string_lossy();
    name.trim_end_matches(COMING).to_owned()
}

/// Each service the record names of the plugin whose update began at `at`, or where it names
/// none, each the version kept had, and each that leads the household to it which the undo of
/// an update stopped.
fn services(ctx: &Ctx, at: &Path) -> Vec<String> {
    let register = super::super::read_or_empty(ctx);
    let aside = record::kept::<Option<Aside>>(Some(&at.join(ABOUT)));
    let was = aside.as_ref().map(|aside| &aside.was);
    let on = register.holds(&plugin_of(at)).or(was).cloned();
    on.into_iter()
        .flat_map(|one| one.services.into_iter().map(|placed| placed.service))
        .chain(aside.into_iter().flat_map(|aside| aside.shut))
        .collect()
}

/// Whether `one` and `other` are the same version, installed by the same act.
fn is_same(one: &Installed, other: &Installed) -> bool {
    one.version == other.version
        && one.manifest == other.manifest
        && one.installed_at == other.installed_at
}

/// Whether the record at `at`, which was read already, is gone or empty: neither is one that
/// lemonfiber wrote, so that it names no plugin says nothing of what is installed.
fn says_nothing(at: &Path) -> bool {
    let text = std::fs::read_to_string(at).unwrap_or_default();
    text.trim().is_empty()
}

/// Bring the plugin of `aside`, whose update was cut off, to the version the record names, or
/// move what was kept out of the way where the record names the plugin no more.
///
/// # Errors
///
/// Where it could not be, where a scheduled run of either version does not end, or where the
/// record is gone or empty, with what was kept left where it is.
async fn settled(ctx: &Ctx, claim: &Claim, aside: &Aside) -> Result<(), Box<Problem>> {
    let (was, to) = (&aside.was, &aside.to);
    let register = super::super::read(ctx)?;
    let record = super::super::kept_at(ctx).filter(|at| says_nothing(at));
    if let Some((record, kept)) = record.zip(super::coming(ctx, &was.plugin)) {
        return Err(Box::new(unrecorded(aside, (&record, &kept))));
    }
    match register.holds(&was.plugin) {
        None => {
            let moved = departing::gone(ctx, &was.plugin).map(|moved| moved.because.why());
            let _ = OptionFuture::from(moved.as_ref().map(|said| ctx.narrator.say(said))).await;
            return Ok(());
        }
        Some(now) if is_same(now, to) => return completed(ctx, aside, register).await,
        Some(_) => {}
    }
    let refused = |why: &str| Box::new(cut_off(was, to, why));
    let stack = crate::app::project::directory(ctx)
        .ok_or(refused("this machine has no stack directory"))?;
    let running = ctx.seams.engine.list(&ctx.settings.project).await;
    running.map_err(|why| refused(&crate::settings::unread(&why)))?;
    ctx.narrator
        .say(&format!(
            "an update of {} to {} was cut off: {} is put back on, with its data",
            was.plugin, to.version, was.version
        ))
        .await;
    let _rested = quiet(ctx, claim, MENDING, [was, to]).await?;
    let (back, restored) = put_back(ctx, aside, &register, (&stack, Since::Kept)).await;
    if restored.placed {
        for noted in &back.noted {
            let said = format!("{}: {}", noted.target, noted.because.to_the_operator());
            ctx.narrator.say(&said).await;
        }
        let_in(ctx, aside).await;
        Ok(())
    } else {
        let refused = refused(&left(&back));
        Err(crate::app::plugins::granting::keys::unkeyed(
            ctx, was, refused,
        ))
    }
}

/// Start what the undo of `aside` stopped so the household could not come in, saying what of
/// it did not start.
async fn let_in(ctx: &Ctx, aside: &Aside) {
    if let Some(unrisen) = opened(ctx, &aside.shut).await {
        ctx.narrator.say(&unrisen).await;
    }
}

/// Finish the update of `aside`, which `register` names the newer version of.
///
/// # Errors
///
/// Where the stack's manifest cannot be read, or a grant the update ends not be ended.
async fn completed(ctx: &Ctx, aside: &Aside, mut register: Register) -> Result<(), Box<Problem>> {
    let (was, to) = (&aside.was, &aside.to);
    let refused = |why: Box<Problem>| Box::new(unfinished(was, to, *why));
    let manifest = super::super::writing::stack_manifest(ctx).map_err(refused)?;
    let mut before = register.clone();
    before.replace(was.clone());
    crate::settings::before::discarded(ctx, to);
    owning::carried(ctx, (was, to), &[]);
    let run = (&manifest, aside.stamp);
    let done = finished(ctx, (was, to), (&before, &mut register), run).await;
    let done = done.map_err(refused)?;
    crate::seed::run::aloud(ctx, &done.followed.unsettled).await;
    crate::seed::run::lost_aloud(ctx, done.followed.watched.as_deref()).await;
    journalled(ctx, aside).map_err(refused)?;
    held(ctx, aside);
    let_in(ctx, aside).await;
    Ok(())
}
