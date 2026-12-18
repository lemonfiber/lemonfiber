//! Replacing an installed plugin with another version of it, as one operation.
//!
//! **Nothing here is new machinery.** The version installed goes back the way a removal
//! takes it back — the rollback layer, judged whole before anything is touched — and
//! the version coming on goes on the way an install puts it on: written, started,
//! proved, and held against a reading of the stack taken before anything moved. What
//! this adds is the one thing neither of those has to answer: what the machine is on
//! if the second half does not hold.
//!
//! **The answer is always one of the two versions, never something between them.** The
//! record of what is installed is written last and only once everything has held, so
//! until then every reader of it still sees the version being replaced. Where the new
//! one does not hold, it goes back through its own install's reversal, and the one it
//! replaced is put back on from its record alone — which is all that is needed, since
//! the record is what every write an install makes was derived from in the first place.
//! What that put back is stated beside the rest, so an operator reading a failed update
//! can see which version they are on without going to look.

use std::path::Path;

use crate::error::Problem;
use crate::instant::Instant;
use crate::plugin::{Install, Installed, Installs, Register, Restored, Update};

use super::super::Ctx;
use super::writing::{carry_out, nowhere_to_write};
use super::{proving, verifying};
use refused::{another_plugin, not_installed, stuck};

mod refused;

/// Replace the installed version of a plugin with the one at this path, or say what
/// doing so would come to.
///
/// # Errors
///
/// Where the source is unreadable or refused, where no version of it is installed,
/// where there is no stack, where the record cannot be read, where the rollback layer
/// will not put the installed version's changes back, or where its containers would not
/// come off. Every one of those is answered before anything is changed. What goes wrong
/// after that is not an error: it is an update that did not hold, and the report says
/// which version the machine is on.
pub(crate) async fn update(
    ctx: &Ctx,
    held: Register,
    plugin: &str,
    path: &Path,
    from: Option<&super::fetching::Fetched<'_>>,
    signers: &[crate::plugin::Signer],
    consent: &super::Consent,
) -> Result<Installs, Box<Problem>> {
    let read = super::installing::accepted(ctx, path, from, signers).await?;
    // The plugin named and the plugin the source holds have to be the one plugin: an
    // update asked for one and carried out on another would replace something nobody
    // named with something nobody read.
    if read.manifest.plugin.id != plugin {
        return Err(Box::new(another_plugin(plugin, &read.manifest.plugin.id)));
    }
    // The stamp the whole update is journalled under, taken before anything is decided
    // so the record of the new version says it was installed at that moment.
    let stamp = ctx.stamp();
    let stack_manifest = super::writing::stack_manifest(ctx)?;
    let (mut would, _) =
        super::installing::settled(&stack_manifest, held.installed(), &read, path, from, stamp);
    let was = installed_as(&held, &would.plugin)?;
    let stack = &super::super::project::directory(ctx)
        .ok_or_else(|| Box::new(nowhere_to_write(&would.plugin)))?;
    let mut without = held.clone();
    without.forget(&was.plugin);
    let wiring = super::standing::standing(ctx, &stack_manifest, &without, &would);
    let served = crate::seed::run::served(ctx).await;
    unheld(ctx, &stack_manifest, &would, without.installed(), &served)?;
    let trusted = crate::plugin::first_party::EMBEDDED;
    super::granting::aimed(&would, trusted)?;
    let (named, kept) =
        super::granting::asked_again(ctx, &stack_manifest, (&without, &was), &mut would, stamp);
    let planned = super::planned::writes(ctx, &would, stack, Some(&crate::plugin::root(path)))?;
    let changes = crate::plugin::changes(&planned);
    let offer = super::offering::updating(&read.digest, &was, &would, &changes, &wiring);
    let (acting, taking) =
        super::offering::answered(ctx, consent, &would, &offer, &super::offering::UPDATING)?;
    let ended = super::granting::updating(
        ctx,
        (&stack_manifest, &held, &without),
        (&was, &mut would),
        (&named, &kept),
        (consent, acting, stamp),
    );
    let mut account = started(&was, &would, &read.manifest, changes, wiring, taking);
    account.install.ended = ended;
    account.reshipped = super::kept::reshipped(ctx, &was, &would, stack, path);
    account.install.waiting =
        super::standing::waiting(ctx, &stack_manifest, without.installed(), &would);
    let at = crate::plugin::owner(&was.plugin);
    let whose = |change: &crate::journal::Change| {
        crate::plugin::owns(&was.plugin, change)
            && !super::super::project::holds(ctx, change)
            && !carried_across(change)
            && !super::kept::in_place(&was, stack, change)
    };

    // A reading and a rehearsal ask the reversal what it would put back, which judges it
    // whole and touches nothing.
    if !acting {
        account.went_back =
            super::super::putting_back::everything(&ctx.clone().rehearsing(), &at, &whose).await?;
        account.install.secured = proving::rehearsed(ctx, &would, acting);
        return Ok(answering(held.installed().to_vec(), account, offer));
    }

    // Every value a recipe asks the operator for is given, and nothing else is, before
    // anything moves.
    let consent = &super::following::consented(ctx, &would.plugin, &read.manifest, consent)?;

    // Judged before anything is taken, for the reason a removal judges first: a refusal
    // heard after the containers were already off would leave the version the record
    // names with nothing of it running.
    super::super::putting_back::admitted(ctx, &at, &whose)?;

    // The first reading, before a byte moves, for the reason an install takes one: what
    // has to be told apart afterwards is a check this update broke from one that was
    // already failing.
    let (standing, before) = verifying::looked(ctx).await?;

    // Said after the last thing that can still refuse and before the first thing that
    // stops, so the sentence is never about a stop that did not happen.
    ctx.narrator
        .say(&stopping(&was, &would, &account.interrupts))
        .await;

    // The installed version comes off. Where its containers will not, nothing else has
    // been touched yet, and that is the last point at which that can be said.
    if !proving::removed(ctx, &was, stack).await {
        return Err(Box::new(stuck(&was)));
    }
    // From here the containers are off, so nothing may leave by `?`: an error now would
    // report a refusal about a machine that is neither version. The judgement above has
    // already passed, so what can still go wrong is the disk, and the answer to that is
    // the same as to a new version that does not hold — the old one goes back on.
    match super::super::putting_back::everything(ctx, &at, &whose).await {
        Ok(went_back) => account.went_back = went_back,
        Err(why) => {
            account.stopped = Some(format!(
                "{} {} could not be taken fully off: {}",
                was.plugin,
                was.version,
                why.detail.unwrap_or(why.summary)
            ));
            account.restored = Some(restored(ctx, &was, stack, stamp).await);
            return Ok(answering(held.installed().to_vec(), account, offer));
        }
    }

    // The one stamp, taken at the start, so what the new version writes and what putting
    // the old one back rewrites read in the history as the one run they are.
    let coming = Coming {
        manifest: &read.manifest,
        would: &would,
        stack,
        source: &crate::plugin::root(path),
        stamp,
        standing: &standing,
        before: &before,
        stack_manifest: &stack_manifest,
        consent,
    };
    let came = match on(ctx, &coming, &mut account.install).await {
        // Recorded last, and only here: until this lands every reader of the record
        // still sees the version being replaced, which is what keeps the machine on
        // one version or the other at every moment of the run.
        Came::Held => match recorded(ctx, &held, &was, &coming, &mut account).await {
            Ok(after) => return claimed(ctx, &coming, account, &after, offer).await,
            Err(why) => Came::Stopped(why),
        },
        // A recipe that did not hold ends the update with a problem, once the new
        // version has gone back and the one it replaced is on again.
        Came::Unfollowed(unfollowed) => return Err(unwound(ctx, unfollowed, &was, &coming).await),
        other => other,
    };

    // The new version did not hold. It goes back through its install's own reversal,
    // and the version it replaced is put on again from its record.
    if let Came::Stopped(why) = came {
        account.stopped = Some(why);
    }
    account.install.reversed = Some(super::reversing(ctx, &would, stack, stamp).await);
    account.restored = Some(restored(ctx, &was, stack, stamp).await);
    Ok(answering(held.installed().to_vec(), account, offer))
}

/// Whether `change` kept a value in the secret store or wrote one into a starting file,
/// which an update carries to the new version rather than putting back: what the plugin's
/// services were started with already holds it, and the new version's install keeps a
/// value the store holds.
fn carried_across(change: &crate::journal::Change) -> bool {
    matches!(
        change.kind,
        crate::journal::Kind::Secret { .. } | crate::journal::Kind::Seeded { .. }
    )
}

/// Record the new version in place of the one it replaced, and put the front door in
/// step with what the update wrote and withdrew. Answers the record as it stands
/// after, or why it could not be written.
async fn recorded(
    ctx: &Ctx,
    held: &Register,
    was: &Installed,
    coming: &Coming<'_>,
    account: &mut Update,
) -> Result<Register, String> {
    let would = coming.would;
    let mut after = held.clone();
    after.forget(&was.plugin);
    let _ = after.record(would.clone());
    super::granting::journalled(
        ctx,
        &would.plugin,
        &was.granted,
        &would.granted,
        coming.stamp,
    )
    .map_err(|why| why.detail.unwrap_or(why.summary))?;
    super::super::record::keep(super::kept_at(ctx).as_deref(), &after).map_err(|why| {
        format!(
            "the record of what is installed could not be written: {}",
            why.meaning
        )
    })?;
    account.install.recorded = true;
    account.install.ended = was
        .granted
        .iter()
        .filter(|held| !would.granted.iter().any(|one| one.alike(held)))
        .map(|held| crate::credential::Ended::of(&was.plugin, held))
        .collect();
    let (lapsed, _) = super::granting::ending_now(
        ctx,
        coming.stack_manifest,
        held.installed(),
        after.installed(),
    );
    let (lapsed, _) = super::granting::ended(ctx, &mut after, &lapsed, coming.stamp)
        .await
        .map_err(|why| why.detail.unwrap_or(why.summary))?;
    account.install.ended.extend(lapsed);
    super::super::hosting::runs_withdrawn(ctx, &crate::scheduled::dropped(was, would)).await;
    super::super::hosting::runs_placed(ctx, std::slice::from_ref(would)).await;
    super::super::scheduled::owe(ctx, std::slice::from_ref(would), None);
    super::kept::kept(ctx, would, coming.source);
    let _ = super::conformance::cleared(ctx, &would.plugin);
    crate::seed::run::reinstalled(ctx).await;
    account.install.awaits =
        super::proving::waiting(ctx, coming.stack_manifest, would, coming.stack).await;
    Ok(after)
}

/// What the update recorded comes to once the claim recipes of the new version have run,
/// where its claim made its part `Ours`.
///
/// # Errors
///
/// The problem a claim recipe that did not hold is said as; the record stays as it is.
async fn claimed(
    ctx: &Ctx,
    coming: &Coming<'_>,
    mut account: Update,
    after: &Register,
    offer: String,
) -> Result<Installs, Box<Problem>> {
    let (manifest, stack) = (coming.manifest, coming.stack_manifest);
    let ran = super::claimed::recorded(ctx, manifest, coming.would, stack).await?;
    account.install.recipes_ran.extend(ran);
    Ok(answering(after.installed().to_vec(), account, offer))
}

/// The account as it stands before anything is done: what would go back is not yet
/// known, and everything the new version would write and prove already is.
fn started(
    was: &Installed,
    would: &Installed,
    manifest: &lemonfiber_plugin::Manifest,
    changes: Vec<crate::plugin::Changing>,
    wiring: super::standing::Standing,
    taking: Vec<crate::plugin::Taking>,
) -> Update {
    Update {
        plugin: was.plugin.clone(),
        from: was.version.clone(),
        to: would.version.clone(),
        interrupts: super::offering::stopping(was),
        went_back: crate::app::putting_back::Reversal::default(),
        install: Install {
            would: would.clone(),
            recorded: false,
            changes,
            proofs: crate::plugin::proofs(manifest),
            against: None,
            verified: None,
            contests: wiring.contests,
            asks: wiring.asks,
            overrides: crate::plugin::overrides(manifest),
            reversed: None,
            recipes_ran: Vec::new(),
            awaits: Vec::new(),
            ended: Vec::new(),
            taking,
            granting: crate::plugin::granting(would),
            sharing: crate::plugin::sharing(would),
            waiting: Vec::new(),
            secured: None,
        },
        reshipped: Vec::new(),
        stopped: None,
        restored: None,
    }
}

/// What an update of `was` to `would` says aloud before it stops `interrupts`.
fn stopping(was: &Installed, would: &Installed, interrupts: &[String]) -> String {
    format!(
        "updating {} from {} to {} stops {} while the new version comes on",
        was.plugin,
        was.version,
        would.version,
        interrupts.join(", ")
    )
}

/// Everything putting the new version on reads, gathered once.
struct Coming<'a> {
    /// The new version's manifest, for the proofs it declares.
    manifest: &'a lemonfiber_plugin::Manifest,
    /// What installing it settles.
    would: &'a Installed,
    /// Where the stack is.
    stack: &'a Path,
    /// The new version's own source.
    source: &'a Path,
    /// The stamp the whole update is journalled under.
    stamp: Instant,
    /// The stack as it was read before anything moved.
    standing: &'a super::super::engine::Stack,
    /// What the stack's own checks said then.
    before: &'a [crate::doctor::Finding],
    /// The stack's manifest, whose services the new version's recipes may call.
    stack_manifest: &'a lemonfiber_manifest::Manifest,
    /// What the operator agreed to and gave, which the recipes run under.
    consent: &'a super::Consent,
}

/// How putting the new version on ended.
enum Came {
    /// Its proofs held and the stack's checks broke nothing.
    Held,
    /// A proof or a check did not hold. Why is in the install's own account.
    NotHeld,
    /// Something stopped it before its proofs could be asked, and this is what.
    Stopped(String),
    /// Its proofs and the stack's checks held, and its recipes did not.
    Unfollowed(super::following::Unfollowed),
}

/// Put the new version on and ask it everything an install asks.
///
/// The same steps as an install, filling in the same account, in the same order: the
/// writes, the start, the plugin's own proofs, then the stack's checks against the
/// reading taken before anything moved. It carries out no reversal of its own; the
/// caller decides what a failure puts back, because on an update that is two things.
async fn on(ctx: &Ctx, coming: &Coming<'_>, install: &mut Install) -> Came {
    let asked = super::planned::asked(ctx, coming.would).await;
    if let Err(why) = super::planned::networked(ctx, coming.stack_manifest, coming.would).await {
        return Came::Stopped(why.detail.unwrap_or(why.summary));
    }
    let put = super::planned::fenced(ctx, coming.would, &asked)
        .and_then(|()| super::planned::writes(ctx, coming.would, coming.stack, Some(coming.source)))
        .and_then(|planned| {
            super::writing::unlinked(ctx, coming.would, coming.stack)
                .and_then(|()| {
                    super::minting::minted(
                        ctx,
                        coming.would,
                        coming.manifest,
                        coming.stamp,
                        crate::plugin::first_party::EMBEDDED,
                    )
                })
                .and_then(|()| carry_out(ctx, &coming.would.plugin, coming.stamp, &planned))
        });
    if let Err(why) = put {
        return Came::Stopped(why.detail.unwrap_or(why.summary));
    }
    if let Some(why) = proving::up(ctx, coming.would, coming.stack).await {
        return Came::Stopped(why);
    }
    install.secured = proving::asked(
        ctx,
        coming.manifest,
        coming.would,
        coming.stack,
        coming.source,
        &mut install.proofs,
    )
    .await;
    install.against = Some(proving::AGAINST);
    if !proving::held(&install.proofs) {
        return Came::NotHeld;
    }
    let checked = crate::plugin::against(
        coming.before,
        &verifying::again(ctx, coming.standing).await,
        &coming.would.service_ids(),
    );
    let held = checked.held();
    install.verified = Some(checked);
    if !held {
        return Came::NotHeld;
    }
    match super::following::followed(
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

/// Take the new version off and put the one it replaced back on, after a recipe of the
/// new version did not hold, and say so.
async fn unwound(
    ctx: &Ctx,
    unfollowed: super::following::Unfollowed,
    was: &Installed,
    coming: &Coming<'_>,
) -> Box<Problem> {
    let back = super::reversing(ctx, coming.would, coming.stack, coming.stamp).await;
    let restored = restored(ctx, was, coming.stack, coming.stamp).await;
    Box::new(unfollowed.problem(
        &coming.would.plugin,
        brought_back(&was.plugin, &back, &restored),
    ))
}

/// What the machine holds after an update whose recipe did not hold was put back, read
/// off what taking the new version off and restoring the one it replaced did.
pub(super) fn brought_back(
    plugin: &str,
    back: &crate::app::putting_back::Reversal,
    restored: &Restored,
) -> String {
    let Restored {
        version,
        placed,
        running,
    } = restored;
    let restoring = match (placed, running) {
        (true, true) => format!(
            "The update was put back, and {plugin} {version} is on again, as the record still \
             says."
        ),
        (true, false) => format!(
            "The update was put back, and {plugin} {version} is in place as the record still \
             says, with its containers not running."
        ),
        (false, _) => format!(
            "The update was put back as far as it could go: the record still names {plugin} \
             {version}, and not everything it placed is on the machine again."
        ),
    };
    let standing: Vec<String> = back
        .left
        .iter()
        .map(|one| format!("{} — {}", one.target, one.because))
        .collect();
    match standing.as_slice() {
        [] => restoring,
        _ => format!(
            "{restoring} Still standing from the new version: {}.",
            standing.join("; ")
        ),
    }
}

/// Put the version an update replaced back on, from its record alone.
///
/// Its record is enough because it is what every write its install made was derived
/// from: the same record yields the same directories and the same document. Nothing is
/// started where the files would not land, since a container started without its
/// document is one Compose has no description of.
async fn restored(ctx: &Ctx, was: &Installed, stack: &Path, stamp: Instant) -> Restored {
    let asked = super::planned::asked(ctx, was).await;
    let networked =
        futures_util::future::OptionFuture::from(super::writing::stack_manifest(ctx).ok().map(
            |manifest| async move { super::planned::networked(ctx, &manifest, was).await.is_ok() },
        ))
        .await
        .unwrap_or(false);
    let startable = networked && super::planned::fenced(ctx, was, &asked).is_ok();
    let placed = super::writing::unlinked(ctx, was, stack).is_ok()
        && super::planned::writes(ctx, was, stack, None)
            .and_then(|planned| carry_out(ctx, &was.plugin, stamp, &planned))
            .is_ok();
    let running = placed && startable && proving::up(ctx, was, stack).await.is_none();
    Restored {
        version: was.version.clone(),
        placed,
        running,
    }
}

/// The report: the listing as the record stands, and this run's one account.
fn answering(installed: Vec<Installed>, update: Update, offer: String) -> Installs {
    Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        agreement: Some(offer),
        rehearsed: false,
        installed,
        install: None,
        removal: None,
        update: Some(Box::new(update)),
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unproxied: false,
    }
}

/// The version of `plugin` the record holds now, which an update replaces.
///
/// # Errors
///
/// Where the record holds no plugin by that name, so there is nothing to update.
fn installed_as(held: &Register, plugin: &str) -> Result<Installed, Box<Problem>> {
    held.installed()
        .iter()
        .find(|one| one.plugin == plugin)
        .cloned()
        .ok_or_else(|| Box::new(not_installed(plugin)))
}

/// Refuse the new version anything another plugin or this machine already holds.
///
/// `others` is every installed plugin but the version being replaced, so an update is
/// never held to what it replaces.
fn unheld(
    ctx: &Ctx,
    stack_manifest: &lemonfiber_manifest::Manifest,
    would: &Installed,
    others: &[Installed],
    served: &[crate::ports::service::Route],
) -> Result<(), Box<Problem>> {
    super::colliding::apart(would, others)?;
    super::forming::declared(would, stack_manifest)?;
    super::pinning::as_trusted(would, crate::plugin::first_party::EMBEDDED)?;
    super::occupied::unoccupied(ctx, would, others, served)
}
