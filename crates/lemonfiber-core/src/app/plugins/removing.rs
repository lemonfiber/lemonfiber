//! Taking a plugin off the machine.
//!
//! **A removal is a rollback with a name on it, and nothing here undoes anything.**
//! Every change an install made is in the journal under the plugin's own name, so what
//! takes them back is the machinery that takes back any other run — the same
//! judgement, the same order, the same record of having done it, the same account
//! given. What is here is the three things that are not a journal entry: the
//! containers, the register, and the question of what the machine would be left
//! without.
//!
//! **It inherits the rollback layer's refusals rather than restating them.** A setting
//! somebody has edited by hand since is drift and is refused rather than overwritten; a
//! change a later change depends on is refused until that one goes back; a change that
//! re-points where data lives says plainly that the data does not move with it. None of
//! those rules is written here, and that is the point — a second copy of them would be a
//! second answer to the same question on the one path where being wrong costs an
//! operator their files.
//!
//! **The containers come off first**, for the reason an install's own reversal takes
//! them off first: nothing on disk records that a container is running, and a service
//! the project no longer declares is one Compose will never be asked about again. So the
//! project is written without the plugin only once its containers are off and its files
//! are back, and it is generated afresh rather than put back, since whatever changed it
//! since the install is still in force.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::error::{Diagnose, Problem, Remedy};
use crate::plugin::{Installed, Register, Removal, Unfilled};

use super::super::Ctx;
use crate::error::codes::plugin::NOTHING_TO_REMOVE;

mod staying;

/// Take a plugin off the machine, or say what taking it off would come to.
///
/// # Errors
///
/// Where nothing by that name is installed, where there is nowhere to look for the
/// record of what was written, where the rollback layer refuses a change — asked before
/// anything is taken, so a refusal leaves the plugin exactly as it was — or where the
/// record of what is installed cannot be written afterwards.
pub(crate) async fn remove(
    ctx: &Ctx,
    held: Register,
    plugin: &str,
    consent: &super::Consent,
) -> Result<crate::plugin::Installs, Box<Problem>> {
    let going = super::absent::named(&held, plugin, NOTHING_TO_REMOVE, "Nothing was removed.")?;

    // Asked before anything is taken, which is the whole of what *before it happens*
    // means: on a rehearsal there is nothing after this, and on a real run the answer
    // is about the machine as it stood when the operator asked.
    //
    // The stack's own services are read for it. A capability a bundled service also
    // fills is one this plugin was a second claimant of, and a second claimant leaving
    // is a contest resolving rather than a capability going — naming it would be a
    // warning about something that is still there.
    let stack = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    let leaves = unfilled(&going, held.installed(), &stack.services);
    let kept = fillers(ctx, &stack, &held).kept_for(&going.plugin);

    // What leaves with the plugin, asked for by the same two answers on every call
    // below: the name the reversal goes by, and which journalled changes are its own. A
    // new value written into a file that goes with the plugin is not put back first.
    let at = crate::plugin::owner(&going.plugin);
    let going_too = made_by(ctx, &going.plugin)?;
    let whose = |change: &crate::journal::Change| {
        crate::plugin::owns(&going.plugin, change)
            && !super::super::project::holds(ctx, change)
            && !rewrote(change, &going_too)
    };

    // What stops, named before anything does. A reading carries it in its report,
    // which is read before the real run is asked for; a real run says it aloud as well,
    // because its report arrives after the containers are already gone, and a sentence
    // about what is about to stop is no use once it has.
    let waited = crate::settings::run::waiting(ctx, &stack, held.installed());
    let (interrupts, unguarded) = interrupted(ctx, &stack, &held, &going).await;
    let (lapsing, ended) = super::granting::removed_with(ctx, &stack, &held, &going);
    let offer = super::offering::removing(&going, &interrupts, &leaves);

    // Judged before anything is taken, and before the answer is: the rollback layer
    // refuses a drifted setting, a change a later one depends on or a guard moved for
    // good, whatever the operator agreed to, and a removal that had already stopped the
    // container when it heard that would leave a plugin the register still calls
    // installed with nothing of it running — the one state this verb must not leave.
    super::super::putting_back::admitted(ctx, &at, &whose)?;
    let acting = super::offering::acting(
        ctx,
        consent,
        &going.plugin,
        &offer,
        &super::offering::REMOVING,
        &[],
    )?;

    // A reading and a rehearsal ask the rollback layer what it would put back, which
    // judges it whole and touches nothing, and stop there: a run that stopped a
    // container here would have changed the machine it only said it would.
    if !acting {
        let went_back =
            super::super::putting_back::everything(&ctx.clone().rehearsing(), &at, &whose).await?;
        return Ok(answering(
            held.installed().to_vec(),
            Removal {
                plugin: going.plugin.clone(),
                interrupts,
                leaves,
                removed: false,
                went_back,
                ended,
            },
            (offer, crate::seed::run::Followed::default()),
        ));
    }

    super::super::project::unedited(ctx)?;
    ctx.narrator
        .say(&interrupting(&going.plugin, &interrupts))
        .await;

    super::unguarded::halted(ctx, &unguarded)
        .await
        .map_err(|why| Box::new(unstopped(&going.plugin, &unguarded, &why)))?;

    // Off the machine before the files that describe it go back.
    let stayed = !taken_off(ctx, &going).await;

    // Carried out through the one call the rehearsal asked, so what goes back is the
    // same machinery reporting rather than a second description of it.
    let mut went_back = super::super::putting_back::everything(ctx, &at, &whose).await?;
    if stayed {
        went_back.left.push(super::still_running(&going.plugin));
    }

    // Written last, the way an install writes it last. Until this lands the plugin is
    // still installed as far as everything that reads the register is concerned, which
    // for a run that died half way is the true answer rather than a plugin the machine
    // reports as gone with its files still on disk.
    let mut after = held;
    after.forget(&going.plugin);
    let directory = super::super::project::directory(ctx).unwrap_or_default();
    staying::Accounts {
        gone: &going,
        stack: &directory,
        made: &going_too,
        others: others(ctx, (&directory, &stack.services), after.installed()),
    }
    .settled(&mut went_back);
    let at = super::kept_at(ctx);
    super::super::record::keep(at.as_deref(), &after)
        .map_err(|why| Box::new(super::unrecordable(&going.plugin, *why, &went_back)))?;
    let _ = super::conformance::cleared(ctx, &going.plugin);
    crate::seed::run::owning::forgotten(ctx, &going);

    // And taken away where nothing is left in it. **A machine that has had a plugin
    // and has none must answer exactly as one that never had one**, and an empty
    // register is still a file — it is counted among the ones whose permissions the
    // diagnosis checks, so leaving it behind is a difference in what the machine says
    // about itself.
    //
    // Best effort, and after the write rather than instead of it: an empty record and
    // no record read as the same answer, so a run that dies between the two has said
    // the same thing either way. What must not happen is the old record surviving, and
    // the write above is what settles that.
    if after.installed().is_empty() {
        let _ = at.map(std::fs::remove_file);
    }
    super::super::project::rewritten(
        ctx,
        &stack,
        after.installed(),
        &crate::plugin::owner(&going.plugin),
        ctx.stamp(),
    )?;
    super::granting::ended(ctx, &mut after, &lapsing, ctx.stamp()).await?;

    forget_kept(ctx, &going, &kept, &mut went_back.left);
    let mut followed = crate::seed::run::reinstalled(ctx).await;
    let returned = super::unguarded::returned(ctx, &stack, (&waited, after.installed())).await;
    followed.unsettled.extend(returned);

    Ok(answering(
        after.installed().to_vec(),
        Removal {
            plugin: going.plugin,
            interrupts,
            leaves,
            removed: true,
            went_back,
            ended,
        },
        (offer, followed),
    ))
}

/// Take `going`'s containers, its pictures and the runs of its scheduled services off the
/// machine: whether none of its containers is left.
async fn taken_off(ctx: &Ctx, going: &Installed) -> bool {
    let directory = super::super::project::directory(ctx).unwrap_or_default();
    let removed = super::proving::removed(ctx, going, &directory).await;
    super::super::project::picturing::cleared(ctx, going);
    let scheduled: Vec<String> = crate::scheduled::all(None, std::slice::from_ref(going))
        .into_iter()
        .map(|one| one.service)
        .collect();
    super::super::hosting::runs_withdrawn(ctx, &scheduled).await;
    removed
}

/// Forget everything kept for `going`: the credentials `kept` for its services, which the
/// next service to take one of their ids would otherwise be handed, its settings and
/// secrets, taken out of `left` too, and its files as shipped.
fn forget_kept(
    ctx: &Ctx,
    going: &Installed,
    kept: &[String],
    left: &mut Vec<crate::app::putting_back::Left>,
) {
    forget_credentials(ctx, &going.plugin, kept);
    crate::settings::forgotten(ctx, going);
    forget_left(ctx, &going.plugin, left);
    super::kept::forgotten(ctx, &going.plugin);
}

/// Every path the journal says `plugin` made, each of which its removal takes away.
///
/// # Errors
///
/// Where the journal is there and cannot be read.
fn made_by(ctx: &Ctx, plugin: &str) -> Result<BTreeSet<String>, Box<Problem>> {
    let journal = super::super::targets::layout(ctx)
        .map(|paths| super::super::recover::journal_at(&paths.journal()))
        .transpose()
        .map_err(|failure| Box::new(failure.problem()))?;
    Ok(journal
        .iter()
        .flat_map(crate::journal::Journal::changes)
        .filter(|change| crate::plugin::owns(plugin, change))
        .filter_map(|change| match &change.kind {
            crate::journal::Kind::Made { path } => Some(path.clone()),
            _ => None,
        })
        .collect())
}

/// Every path of each part still here, with whose it is: the directories of the stack's own
/// `services` beneath `directory`, and those of each of `installed` with every file the
/// journal says it made and the configuration of a service it shares. A journal that cannot
/// be read names no file, so what lies there stays unaccounted for.
fn others(
    ctx: &Ctx,
    (directory, services): (&Path, &[lemonfiber_manifest::Service]),
    installed: &[Installed],
) -> Vec<(String, PathBuf)> {
    let named = |name: &str, service: &str| {
        staying::trees(directory, service).map(|path| (name.to_owned(), path))
    };
    let mut others: Vec<(String, PathBuf)> = services
        .iter()
        .flat_map(|service| named(&service.id, &service.id))
        .collect();
    for one in installed {
        let shared = one.services.iter().filter_map(|placed| {
            placed
                .fields
                .shares_config
                .as_ref()
                .and(placed.fronts.as_deref())
        });
        others.extend(
            one.services
                .iter()
                .map(|placed| placed.service.as_str())
                .chain(shared)
                .flat_map(|service| named(&one.plugin, service)),
        );
        others.extend(
            made_by(ctx, &one.plugin)
                .unwrap_or_default()
                .into_iter()
                .map(PathBuf::from)
                .filter(|path| !path.is_dir())
                .map(|path| (one.plugin.clone(), path)),
        );
    }
    others
}

/// Whether `change` wrote a new value of a secret into one of the files `going`.
fn rewrote(change: &crate::journal::Change, going: &BTreeSet<String>) -> bool {
    matches!(&change.kind, crate::journal::Kind::Seeded { path, .. } if going.contains(path))
}

/// Take out of `left` each setting and secret in `plugin`'s namespace whose value the secret
/// store no longer holds: nothing of it is left behind.
fn forget_left(ctx: &Ctx, plugin: &str, left: &mut Vec<crate::app::putting_back::Left>) {
    let secrets = crate::settings::Stores::of(ctx).secrets;
    left.retain(|one| {
        !crate::settings::in_namespace(&one.target, plugin) || secrets.value(&one.target).is_some()
    });
}

/// Forget each of these credentials of `plugin` from the secret store, journalled under
/// the plugin's removal by the fingerprint of what each held.
///
/// Best effort, as keeping them is: the plugin is already off the record by here, and a
/// credential that would not go is one nothing reads until a plugin of the same id
/// arrives.
fn forget_credentials(ctx: &Ctx, plugin: &str, kept: &[String]) {
    let operation = crate::plugin::owner(plugin);
    for setting in kept {
        let _ = super::super::targets::forget_secret(ctx, setting, &operation);
    }
}

/// Who fills each ask while everything in `held` is installed.
fn fillers(
    ctx: &Ctx,
    stack: &lemonfiber_manifest::Manifest,
    held: &Register,
) -> crate::wiring::Fillers {
    let chosen = super::super::targets::chosen_fillers(ctx);
    crate::wiring::Fillers::of(stack, held.installed(), &chosen, None)
        .numbered(crate::app::targets::ordinals(ctx))
}

/// Every service a removal of `going` from `held` stops, its own first; and of those, each
/// running one it would leave without the one guard it runs inside the network of.
async fn interrupted(
    ctx: &Ctx,
    stack: &lemonfiber_manifest::Manifest,
    held: &Register,
    going: &Installed,
) -> (Vec<String>, Vec<String>) {
    let mut without = held.clone();
    without.forget(&going.plugin);
    let mut interrupts = super::offering::stopping(going);
    let unguarded: Vec<String> = super::unguarded::running(ctx, stack, without.installed())
        .await
        .into_iter()
        .filter(|service| !interrupts.contains(service))
        .collect();
    interrupts.extend(unguarded.iter().cloned());
    (interrupts, unguarded)
}

/// The refusal of a removal of `plugin`, which keeps `services` off the internet, where they
/// would not stop first.
fn unstopped(plugin: &str, services: &[String], why: &str) -> Problem {
    Problem::new(
        crate::error::codes::plugin::UNGUARDED_RUNNING,
        format!(
            "{plugin} was not removed, since {} would not stop",
            services.join(", ")
        ),
        "It reaches the internet only from inside the guard this removes, so it stops before \
         that guard goes. Nothing was removed.",
        Remedy::new("Stop the stack, then remove it").with_detail("lemonfiber down"),
    )
    .with_detail(why)
}

/// The report, which is the listing as it stands plus what this run came to and what the
/// steps after it did.
fn answering(
    installed: Vec<Installed>,
    removal: Removal,
    (offer, followed): (String, crate::seed::run::Followed),
) -> crate::plugin::Installs {
    crate::plugin::Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        agreement: Some(offer),
        rehearsed: false,
        installed,
        install: None,
        removal: Some(removal),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        unsettled: followed.unsettled,
        watched: followed.watched,
        guards: Vec::new(),
        unproxied: false,
    }
}

/// The sentence said before a removal stops anything.
///
/// Says *for good* because that is the part an operator would otherwise assume the
/// other way: every other verb here that stops a service is one somebody starts again,
/// and this one leaves nothing behind to start.
fn interrupting(plugin: &str, services: &[String]) -> String {
    format!(
        "removing {plugin} stops {} — for good, since nothing is left to start again",
        services.join(", ")
    )
}

/// What this machine would have nothing filling once the plugin is off it.
///
/// Read against what would still be installed rather than against what is: the question
/// an operator is being asked is about the machine afterwards, and answering it about
/// the machine now would name nothing, every time.
///
/// Everything still filling it is consulted, the stack's own services included: a
/// capability a bundled service also fills is one this plugin was a second claimant of,
/// and a second claimant leaving is a contest resolving rather than a capability going.
/// What is named here is a capability only this plugin fills, which is the one case an
/// operator cannot find out about any other way.
fn unfilled(
    going: &Installed,
    held: &[Installed],
    stack: &[lemonfiber_manifest::Service],
) -> Vec<Unfilled> {
    let elsewhere: BTreeSet<&str> = held
        .iter()
        .filter(|one| one.plugin != going.plugin)
        .flat_map(|one| one.provides.iter())
        .map(String::as_str)
        .chain(
            stack
                .iter()
                .flat_map(|service| service.provides.iter())
                .map(String::as_str),
        )
        .collect();
    going
        .provides
        .iter()
        .filter(|capability| !elsewhere.contains(capability.as_str()))
        .map(|capability| Unfilled {
            capability: capability.clone(),
            filled_by: going.plugin.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
