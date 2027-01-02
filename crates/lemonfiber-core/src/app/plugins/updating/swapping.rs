//! Taking one version of a plugin off and putting another on in its place: what an update
//! does, and what undoing one does the other way.

use std::path::Path;

use futures_util::future::BoxFuture;

use crate::app::Ctx;
use crate::app::project::Asked;
use crate::app::putting_back::Noted;
use crate::app::staying::Staying;
use crate::error::Problem;
use crate::instant::Instant;
use crate::plugin::{Install, Installed, Register, Update, told_apart};
use crate::seed::run::Followed;

use super::super::aside::{Returning, Since};
use super::super::writing::{carry_out, unwritable};
use super::super::{aside, conformance, proving, verifying};
use super::owing;
use super::recording::recorded;
use super::refused::stuck;
use super::restored;

mod closed;
mod giving_up;
pub(super) mod running;
use closed::KeptOut;
pub(in crate::app::plugins) use closed::{closing, opened, staying, unlaid};
use giving_up::{GivenUp, given_again, given_up};

/// What a swap of one version for another is made with.
pub(in crate::app::plugins) struct Swapping<'a> {
    /// The record as it stands.
    pub(in crate::app::plugins) held: &'a Register,
    /// The manifest of the version that comes on.
    pub(in crate::app::plugins) manifest: &'a lemonfiber_plugin::Manifest,
    /// Where that version's source is.
    pub(in crate::app::plugins) source: &'a Path,
    /// Where the stack is.
    pub(in crate::app::plugins) stack: &'a Path,
    /// The stack's manifest.
    pub(in crate::app::plugins) stack_manifest: &'a lemonfiber_manifest::Manifest,
    /// The stamp all of it is journalled under.
    pub(in crate::app::plugins) stamp: Instant,
    /// What the operator agreed to and gave.
    pub(in crate::app::plugins) consent: &'a super::super::Consent,
    /// What is said before anything stops.
    pub(in crate::app::plugins) saying: &'a str,
    /// The version kept that comes back with its data, where this undoes an update.
    pub(in crate::app::plugins) returning: Option<&'a Returning<'a>>,
}

/// What putting `was` back would take away, judged whole with nothing touched.
///
/// # Errors
///
/// Where the rollback layer will not put it back.
pub(super) async fn rehearsed(
    ctx: &Ctx,
    was: &Installed,
    stack: &Path,
) -> Result<crate::app::putting_back::Reversal, Box<Problem>> {
    let (at, whose) = (crate::plugin::owner(&was.plugin), leaving(ctx, was, stack));
    crate::app::putting_back::everything(&ctx.clone().rehearsing(), &at, &whose).await
}

/// How putting one version on in place of another ended.
pub(in crate::app::plugins) enum Swapped {
    /// The new version is on.
    On {
        /// The record as it stands after.
        after: Register,
        /// What the steps after it came to.
        followed: Followed,
        /// What is said of whoever is kept out of the household again.
        said: Vec<Noted>,
    },
    /// It did not hold, and the version it was to replace was put back: what leads the
    /// household there and stays stopped, since that version could not be, and whether the
    /// older data itself stood in the way.
    Back(KeptOut),
}

/// Take `was` off and put `would` on in its place, as `swapping` says: the record as it
/// stands after, or where `would` did not hold and `was` was put back, as `account` says,
/// what stays stopped for it.
///
/// # Errors
///
/// Every refusal made before anything is written, with `was` as it stood, and a recipe of
/// `would` that did not hold, with `was` put back.
pub(in crate::app::plugins) fn swapped<'a>(
    ctx: &'a Ctx,
    swapping: &'a Swapping<'a>,
    versions: (&'a Installed, &'a mut Installed),
    account: &'a mut Update,
) -> BoxFuture<'a, Result<Swapped, Box<Problem>>> {
    Box::pin(moved(ctx, swapping, versions, account))
}

/// [`swapped`], step by step.
async fn moved(
    ctx: &Ctx,
    swapping: &Swapping<'_>,
    (was, would): (&Installed, &mut Installed),
    account: &mut Update,
) -> Result<Swapped, Box<Problem>> {
    let (stack, stamp) = (swapping.stack, swapping.stamp);
    let (at, whose) = (crate::plugin::owner(&was.plugin), leaving(ctx, was, stack));
    if swapping.returning.is_none() {
        aside::swept(ctx);
    }

    crate::settings::Stores::read(ctx)?;

    // Judged before anything is taken, for the reason a removal judges first: a refusal
    // heard after the containers were already off would leave the version the record
    // names with nothing of it running.
    crate::app::putting_back::admitted(ctx, &at, &whose)?;

    let owing = proving::held_back(&account.install.waiting, would);
    let asked = super::super::ahead::replacing(ctx, (was, would), &owing).await?;

    // The first reading, before a byte moves, for the reason an install takes one: what
    // has to be told apart afterwards is a check this update broke from one that was
    // already failing.
    let (standing, before) = verifying::looked(ctx).await?;

    let staying = match swapping.returning {
        Some(returning) => closed::staying(ctx, returning, swapping.stack_manifest).await?,
        None => None,
    };
    aside::begun(ctx, &was.plugin)?;

    // Said after the last thing that can still refuse and before the first thing that
    // stops, so the sentence is never about a stop that did not happen.
    ctx.narrator.say(swapping.saying).await;

    let off = taken_off(ctx, swapping, (was, would), account).await?;
    let (was, held, over) = (&off.was, &off.held, &off.over);
    let returns = aside::returned_to(swapping.returning);
    let aside = &keeping(ctx, (was, would), held, (stack, over, &returns), stamp).await?;
    // From here the containers are off, so nothing may leave by `?`: an error now would
    // report a refusal about a machine that is neither version. The judgement above has
    // already passed, so what can still go wrong is the disk, and the answer to that is
    // the same as to a new version that does not hold — the old one goes back on.
    match crate::app::putting_back::everything(ctx, &at, &whose).await {
        Ok(went_back) => account.went_back = went_back,
        Err(why) => {
            account.stopped = Some(untaken((was, would), *why));
            let back = restored(ctx, (was, would, held.installed()), stack, stamp).await;
            given_again(ctx, over).await;
            if back.placed {
                aside::dropped(ctx, &was.plugin);
            }
            account.restored = Some(back);
            return Ok(Swapped::Back(KeptOut::default()));
        }
    }

    // The one stamp, taken at the start, so what the new version writes and what putting
    // the old one back rewrites read in the history as the one run they are.
    let coming = Coming {
        manifest: swapping.manifest,
        waiting: &owing::owing(would, was, &account.install),
        aside,
        would,
        stack,
        source: swapping.source,
        stamp,
        standing: &standing,
        before: &before,
        stack_manifest: swapping.stack_manifest,
        consent: swapping.consent,
        returning: swapping.returning,
        staying: staying.as_ref(),
    };
    let mut out = KeptOut::default();
    let came = match on(ctx, &coming, asked, &mut account.install, &mut out).await {
        // Recorded last, and only here: until this lands every reader of the record
        // still sees the version being replaced, which is what keeps the machine on
        // one version or the other at every moment of the run.
        Came::Held => match recorded(ctx, held, was, &coming, account).await {
            Ok((after, mut followed)) => {
                followed.unsettled.extend(out.untold);
                return Ok(Swapped::On {
                    after,
                    followed,
                    said: out.said,
                });
            }
            Err(stopped) => stopped,
        },
        // A recipe that did not hold ends the update with a problem, once the new
        // version has gone back and the one it replaced is on again.
        Came::Unfollowed(recipe) => return Err(unwound(ctx, recipe, held, &coming).await),
        other => other,
    };

    // The new version did not hold. It goes back through its install's own reversal,
    // and the version it replaced is put on again with the data it had.
    if let Came::Stopped(why) = came {
        account.stopped = Some(why);
    }
    account.install.recorded = false;
    let (back, restored) = aside::put_back(ctx, aside, held, (stack, Since::Goes)).await;
    account.install.reversed = Some(back);
    if let Some(lifted) = out.lifted.take() {
        conformance::laid_again(ctx, lifted);
    }
    if restored.placed {
        let unrisen = opened(ctx, &std::mem::take(&mut out.shut)).await;
        let said: Vec<String> = account.stopped.take().into_iter().chain(unrisen).collect();
        account.stopped = (!said.is_empty()).then(|| said.join(". "));
    }
    account.restored = Some(restored);
    Ok(Swapped::Back(out))
}

/// The version an update replaces, once nothing of it runs.
struct TakenOff {
    /// It, with each mount its files came along into.
    was: Installed,
    /// The register that holds it so.
    held: Register,
    /// What the stack runs itself that stopped for it.
    over: GivenUp,
}

/// `was` with its containers off, once what its services keep in volumes nobody named came along
/// into what `would` mounts, as `account` says.
///
/// # Errors
///
/// Where the files could not come along, or its containers would not come off: nothing else has
/// been touched then, and what was stopped for it runs again.
async fn taken_off(
    ctx: &Ctx,
    swapping: &Swapping<'_>,
    (was, would): (&Installed, &Installed),
    account: &mut Update,
) -> Result<TakenOff, Box<Problem>> {
    let (held, stack) = (swapping.held, swapping.stack);
    let over = given_up(ctx, stack, (was, swapping.returning)).await?;
    let along = &mut account.carried_over;
    let brought =
        super::super::bringing_along::brought(ctx, (was, would), (held, stack), along).await;
    let refused = match brought {
        Ok((was, held, staying)) => {
            if proving::removed(ctx, &was, (stack, &staying)).await {
                return Ok(TakenOff { was, held, over });
            }
            Box::new(stuck(&was, would))
        }
        Err(refused) => refused,
    };
    aside::dropped(ctx, &was.plugin);
    given_again(ctx, &over).await;
    Err(refused)
}

/// Whether putting `was`, the version an update replaces, back takes `change` away: one
/// its plugin made that the project does not hold, that the update does not carry across,
/// and that is not kept in place in `stack`.
fn leaving<'a>(
    ctx: &'a Ctx,
    was: &'a Installed,
    stack: &'a Path,
) -> impl Fn(&crate::journal::Change) -> bool + 'a {
    move |change| {
        crate::plugin::owns(&was.plugin, change)
            && !crate::app::project::holds(ctx, change)
            && !carried_across(change)
            && !super::super::kept::in_place(was, stack, change)
    }
}

/// Whether an update carries `change` to the new version rather than putting it back: a
/// value it kept in the secret store or wrote into a starting file, which what the plugin's
/// services were started with already holds and the new version's install keeps, a grant,
/// which the record of the version replaced holds and the update ends or keeps on its own,
/// or a guard's move onto its plugin, where the new version stands as the one it replaces did.
fn carried_across(change: &crate::journal::Change) -> bool {
    matches!(
        change.kind,
        crate::journal::Kind::Secret { .. }
            | crate::journal::Kind::Seeded { .. }
            | crate::journal::Kind::Granted { .. }
            | crate::journal::Kind::MovedInPlace { .. }
    )
}

/// Everything putting the new version on reads, gathered once.
pub(super) struct Coming<'a> {
    /// The new version's manifest, for the proofs it declares.
    pub(super) manifest: &'a lemonfiber_plugin::Manifest,
    /// What installing it settles.
    pub(super) would: &'a Installed,
    /// Each of its services held back until the operator gives what it needs, whose proofs
    /// it owes.
    pub(super) waiting: &'a [String],
    /// Where the stack is.
    pub(super) stack: &'a Path,
    /// The new version's own source.
    pub(super) source: &'a Path,
    /// The stamp the whole update is journalled under.
    pub(super) stamp: Instant,
    /// The version replaced, as it is kept until the new one holds.
    pub(super) aside: &'a aside::Aside,
    /// The stack as it was read before anything moved.
    pub(super) standing: &'a crate::app::engine::Stack,
    /// What the stack's own checks said then.
    pub(super) before: &'a [crate::doctor::Finding],
    /// The stack's manifest, whose services the new version's recipes may call.
    pub(super) stack_manifest: &'a lemonfiber_manifest::Manifest,
    /// What the operator agreed to and gave, which the recipes run under.
    pub(super) consent: &'a super::super::Consent,
    /// The version kept that comes back with its data, where this undoes an update.
    pub(super) returning: Option<&'a Returning<'a>>,
    /// Who may stay in the household its data brings back, where it brings accounts back.
    pub(super) staying: Option<&'a Staying>,
}

/// How putting the new version on ended.
pub(super) enum Came {
    /// Its proofs held and the stack's checks broke nothing.
    Held,
    /// A proof or a check did not hold. Why is in the install's own account.
    NotHeld,
    /// Something stopped it before its proofs could be asked, and this is what.
    Stopped(String),
    /// Its proofs and the stack's checks held, and its recipes did not.
    Unfollowed(super::super::following::Unfollowed),
}

impl From<Box<Problem>> for Came {
    fn from(why: Box<Problem>) -> Self {
        Self::Stopped(why.detail.unwrap_or(why.summary))
    }
}

/// Put the new version on and ask it everything an install asks.
///
/// The same steps as an install, filling in the same account, in the same order: the
/// writes, the start, the plugin's own proofs, then the stack's checks against the
/// reading taken before anything moved. It carries out no reversal of its own; the
/// caller decides what a failure puts back, because on an update that is two things.
/// `asked` is what the engine's host was asked before the version it replaces stopped. What
/// leads the household to its services and is stopped still is in `out` when it ends.
async fn on(
    ctx: &Ctx,
    coming: &Coming<'_>,
    asked: Asked,
    install: &mut Install,
    out: &mut KeptOut,
) -> Came {
    if let Err(why) =
        super::super::planned::networked(ctx, coming.stack_manifest, coming.would).await
    {
        return Came::from(why);
    }
    if let Some(returning) = coming.returning
        && let Err(why) = aside::given_back(ctx, returning, coming.stack).await
    {
        return Came::Stopped(why);
    }
    let put = written(ctx, coming, &asked);
    asked.let_go(ctx);
    if let Err(why) = put {
        return Came::from(why);
    }
    if let Some(staying) = coming.staying {
        let on = (coming.would, coming.stack, coming.waiting);
        let noted = coming
            .returning
            .is_some_and(|returning| aside::is_noted(returning.at));
        let settled = closed::withdrawn(
            ctx,
            (staying, noted),
            on,
            (coming.stack_manifest, coming.aside, out),
        )
        .await;
        if let Err(why) = settled {
            return Came::Stopped(why);
        }
    }
    if let Err(why) = aside::came_on(ctx, &coming.would.plugin) {
        return Came::from(why);
    }
    if let Some(why) = proving::up(ctx, coming.would, coming.stack, coming.waiting).await {
        return Came::Stopped(why);
    }
    install.secured = proving::asked(
        ctx,
        coming.manifest,
        (coming.would, coming.waiting),
        coming.stack,
        coming.source,
        &mut install.proofs,
    )
    .await;
    install.against = Some(proving::AGAINST);
    if !proving::held_but_owed(&install.proofs, &coming.would.owed) {
        return Came::NotHeld;
    }
    let checked = verifying::verified(ctx, (coming.standing, coming.before), coming.would).await;
    let held = checked.held();
    install.verified = Some(checked);
    if !held {
        return Came::NotHeld;
    }
    let runs = running::told(ctx, (coming.would, &coming.aside.was)).await;
    if let Some(why) = runs.other {
        return Came::Stopped(why);
    }
    out.untold = runs.untold;
    if coming.returning.is_some() {
        return Came::Held;
    }
    match super::super::following::followed(
        ctx,
        coming.manifest,
        coming.would,
        &coming.stack_manifest.services,
        coming.consent,
        coming.stamp,
    )
    .await
    {
        Ok(ran) => {
            install.recipes_ran = ran;
            Came::Held
        }
        Err(unfollowed) => Came::Unfollowed(unfollowed),
    }
}

/// Write the new version's files, its secrets and its adapters' credentials.
///
/// # Errors
///
/// Why any of it could not be, or a fenced service of it could not start.
fn written(ctx: &Ctx, coming: &Coming<'_>, asked: &Asked) -> Result<(), Box<Problem>> {
    super::super::planned::fenced(ctx, coming.would, asked)
        .and_then(|()| {
            super::super::planned::writes(ctx, coming.would, coming.stack, Some(coming.source))
        })
        .and_then(|planned| {
            super::super::writing::unlinked(ctx, coming.would, coming.stack)
                .and_then(|()| {
                    super::super::minting::minted(
                        ctx,
                        coming.would,
                        coming.manifest,
                        coming.stamp,
                        crate::plugin::first_party::TRUSTED,
                    )
                })
                .and_then(|()| carry_out(ctx, coming.would, coming.stamp, &planned))
        })
        .and_then(|()| handed(ctx, (coming.stack_manifest, coming.would, coming.stack)))
}

/// Hand each adapter of `would` its media server's administrator's credential, as the store
/// holds it.
///
/// # Errors
///
/// Where one beneath `stack` would not take it.
fn handed(
    ctx: &Ctx,
    (manifest, would, stack): (&lemonfiber_manifest::Manifest, &Installed, &Path),
) -> Result<(), Box<Problem>> {
    let handed = crate::app::targets::handed_again(ctx, manifest, would);
    handed.map_err(|why| Box::new(unwritable(stack, &why)))
}

/// Keep `was`, which the update stamped `stamp` replaces with `would`, before anything of it
/// is written over, and what each service of `returning` holds, whose older data comes back.
///
/// # Errors
///
/// Where it could not be kept: it is started again as `held`, the record, names it, and so is
/// what was stopped of `over`, which the stack runs itself.
async fn keeping(
    ctx: &Ctx,
    (was, would): (&Installed, &Installed),
    held: &Register,
    (stack, over, returning): (&Path, &GivenUp, &[String]),
    stamp: Instant,
) -> Result<aside::Aside, Box<Problem>> {
    match aside::kept(ctx, (was, would), (stack, returning), stamp).await {
        Ok(aside) => Ok(aside),
        Err(why) => {
            let restored = restored(ctx, (was, would, held.installed()), stack, stamp).await;
            given_again(ctx, over).await;
            Err(Box::new(aside::unkept(was, &restored, *why)))
        }
    }
}

/// What an update to `would` says where `was` could not be taken off for `why`.
fn untaken((was, would): (&Installed, &Installed), why: Problem) -> String {
    format!(
        "{} {} could not be taken fully off: {}",
        was.plugin,
        told_apart(was, would).0,
        why.detail.unwrap_or(why.summary)
    )
}

/// Take the new version off and put the one it replaced back on, after a recipe of the
/// new version did not hold, and say so.
async fn unwound(
    ctx: &Ctx,
    unfollowed: super::super::following::Unfollowed,
    held: &Register,
    coming: &Coming<'_>,
) -> Box<Problem> {
    let (back, restored) =
        aside::put_back(ctx, coming.aside, held, (coming.stack, Since::Goes)).await;
    Box::new(unfollowed.problem(
        &coming.would.plugin,
        super::brought_back(&coming.would.plugin, &back, &restored),
    ))
}
