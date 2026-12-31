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
//! replaced is put back on from what was kept of it ([`aside`]): its record, which every
//! write an install makes is derived from, and the data of each service that ran on
//! another image.
//! What that put back is stated beside the rest, so an operator reading a failed update
//! can see which version they are on without going to look.

use std::path::Path;

use crate::error::Problem;
use crate::plugin::{Install, Installed, Installs, Register, Restored, Update};
use crate::ports::asking::Nobody;

use super::super::Ctx;
use super::writing::nowhere_to_write;
use super::{aside, proving};
pub(super) use recording::finished;
use refused::{another_plugin, installed_as, unheld};
pub(super) use restoring::restored;
pub(super) use swapping::{closing, opened, staying, swapped, unlaid, Swapped, Swapping};

mod owing;
mod recording;
mod refused;
mod restoring;
mod swapping;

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
    let stamp = aside::moment(ctx);
    let stack_manifest = super::writing::stack_manifest(ctx)?;
    let (mut would, _) =
        super::installing::settled(&stack_manifest, held.installed(), &read, path, from, stamp);
    let was = installed_as(&held, &would.plugin)?;
    let stack = &super::super::project::directory(ctx)
        .ok_or_else(|| Box::new(nowhere_to_write(&would.plugin)))?;
    let mut without = held.clone();
    without.forget(&was.plugin);
    let mut wiring = super::standing::standing(ctx, &stack_manifest, (&held, &without), &would);
    let served = crate::seed::run::served(ctx).await;
    unheld(ctx, &stack_manifest, &would, without.installed(), &served)?;
    let trusted = crate::plugin::first_party::TRUSTED;
    super::granting::aimed(&would, trusted)?;
    let (named, kept) =
        super::granting::asked_again(ctx, &stack_manifest, (&without, &was), &mut would, stamp);
    let planned = super::planned::writes(ctx, &would, stack, Some(&crate::plugin::root(path)))?;
    let changes = crate::plugin::changes(&planned);
    let held_back = super::standing::waiting(ctx, &stack_manifest, without.installed(), &would);
    wiring.restarts = super::interrupting::restarts(ctx, &would, Some(&was), &held_back).await;
    wiring.idle = super::standing::met(ctx, without.installed(), wiring.idle).await;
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
    account.steps = crate::update::run::moving::stepped(ctx, &was, &would);
    account.reshipped = super::kept::reshipped(ctx, &was, &would, stack, path);
    account.install.waiting =
        super::standing::waiting(ctx, &stack_manifest, without.installed(), &would);
    // A reading and a rehearsal ask the reversal what it would put back, which judges it
    // whole and touches nothing.
    if !acting {
        super::interrupting::said(ctx, &would, &account.install.restarts).await;
        account.went_back = swapping::rehearsed(ctx, &was, stack).await?;
        account.install.secured = proving::rehearsed(ctx, &would, acting);
        return Ok(answering(held.installed().to_vec(), account, offer));
    }

    // Every value a recipe asks the operator for is given, and nothing else is, before
    // anything moves.
    let consent = &super::following::consented(&Nobody, &read.manifest, consent)?;
    let swapping = Swapping {
        held: &held,
        manifest: &read.manifest,
        source: &crate::plugin::root(path),
        stack,
        stack_manifest: &stack_manifest,
        stamp,
        consent,
        saying: &stopping(&was, &would, &account.interrupts),
        returning: None,
    };
    match swapping::swapped(ctx, &swapping, (&was, &mut would), &mut account).await? {
        Swapped::On {
            after, followed, ..
        } => claimed(ctx, &swapping, &would, account, (after, followed), offer).await,
        Swapped::Back(_) => Ok(answering(held.installed().to_vec(), account, offer)),
    }
}

/// What the update recorded comes to once a guard's is journalled as made for good, the
/// claim recipes of the new version have run, where its claim made its part `Ours`, and each
/// of its services let reach the core is connected to it.
///
/// # Errors
///
/// Where a guard's cannot be journalled, and the problem a claim recipe that did not hold is
/// said as; the record stays as it is, and what the outside watcher lost is said aloud.
async fn claimed(
    ctx: &Ctx,
    swapping: &Swapping<'_>,
    would: &Installed,
    mut account: Update,
    (after, followed): (Register, crate::seed::run::Followed),
    offer: String,
) -> Result<Installs, Box<Problem>> {
    let (manifest, stack) = (swapping.manifest, swapping.stack_manifest);
    let ran = async {
        super::guarding::journalled(ctx, stack, would)?;
        super::claimed::recorded(ctx, manifest, would, stack).await
    }
    .await;
    let ran = crate::seed::run::or_aloud(ctx, ran, followed.watched.as_deref()).await?;
    account.install.recipes_ran.extend(ran);
    account.install.core = super::granting::reaching::let_in(ctx, would, &[]).await;
    Ok(Installs {
        unsettled: followed.unsettled,
        watched: followed.watched,
        ..answering(after.installed().to_vec(), account, offer)
    })
}

/// The account as it stands before anything is done: what would go back is not yet
/// known, and everything the new version would write and prove already is.
pub(super) fn started(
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
            restarts: wiring.restarts,
            contests: wiring.contests,
            standing_by: wiring.idle,
            asks: wiring.asks,
            overrides: crate::plugin::overrides(manifest),
            reversed: None,
            recipes_ran: Vec::new(),
            awaits: Vec::new(),
            core: None,
            ended: Vec::new(),
            taking,
            granting: crate::plugin::granting(would),
            reaching: would.let_through(),
            sharing: crate::plugin::sharing(would),
            waiting: Vec::new(),
            secured: None,
        },
        steps: Vec::new(),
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
        unsettled: Vec::new(),
        watched: None,
        guards: Vec::new(),
        unproxied: false,
    }
}
