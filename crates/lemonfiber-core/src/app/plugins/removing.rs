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

use crate::app::putting_back::Reversal;
use crate::error::{Diagnose, Problem, Remedy, State};
use crate::plugin::{Installed, Register, Removal, Unfilled};

use super::super::Ctx;
use crate::error::codes::plugin::{NOTHING_TO_REMOVE, UNRECORDABLE};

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
    let kept = kept_for(ctx, (&stack, held.installed()), &going.plugin);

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
    let interrupts = super::offering::stopping(&going);
    let (lapsing, ended) = super::granting::removed_with(ctx, &stack, &held, &going);
    let offer = super::offering::removing(&going, &leaves);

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
        let went_back = rehearsed(ctx, (&at, &going.plugin), &whose).await?;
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
    super::granting::keys::taken(ctx, &going)?;
    ctx.narrator
        .say(&interrupting(&going.plugin, &interrupts))
        .await;

    // Off the machine before the files that describe it go back.
    let stayed = !taken_off(ctx, &going).await;

    // Carried out through the one call the rehearsal asked, so what goes back is the
    // same machinery reporting rather than a second description of it.
    let mut went_back = super::super::putting_back::everything(ctx, &at, &whose)
        .await
        .map_err(|why| super::granting::keys::unkeyed(ctx, &going, why))?;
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
        .map_err(|why| Box::new(still_recorded(&going.plugin, *why, &went_back)))?;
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

    forget_kept(ctx, &going, &kept, &mut went_back);
    let followed = crate::seed::run::reinstalled(ctx).await;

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

/// The credentials kept for the services of `plugin`, one of `installed` beside `stack`.
fn kept_for(
    ctx: &Ctx,
    (stack, installed): (&lemonfiber_manifest::Manifest, &[Installed]),
    plugin: &str,
) -> Vec<String> {
    crate::wiring::Fillers::of(
        stack,
        installed,
        &super::super::targets::chosen_fillers(ctx),
        None,
    )
    .numbered(crate::app::targets::ordinals(ctx))
    .kept_for(plugin)
}

/// `plugin` came off, `back` being what went back, and the record of what is installed, which
/// still names it, could not be written.
fn still_recorded(plugin: &str, why: Problem, back: &Reversal) -> Problem {
    let standing: Vec<String> = back
        .left
        .iter()
        .map(|one| format!("{} — {}", one.target, one.because))
        .collect();
    let standing = if standing.is_empty() {
        String::new()
    } else {
        format!(" Still standing: {}.", standing.join("; "))
    };
    Problem::new(
        UNRECORDABLE,
        format!("{plugin} came off, and the record of what is installed still names it"),
        format!(
            "What it placed went back, and its services hold no key lemonfiber answers to.{standing}"
        ),
        Remedy::new("Check the permissions on the configuration directory, then remove it again")
            .with_detail(format!("lemonfiber plugin remove {plugin}")),
    )
    .in_state(State::Guided)
    .caused_by(why)
}

/// What taking `plugin`, whose changes are `whose` and called `at`, off would put back and do with
/// what an act on it that was cut off kept, with nothing touched.
///
/// # Errors
///
/// Where the rollback layer will not put it back.
async fn rehearsed(
    ctx: &Ctx,
    (at, plugin): (&str, &str),
    whose: &(dyn Fn(&crate::journal::Change) -> bool + Sync),
) -> Result<crate::app::putting_back::Reversal, Box<Problem>> {
    let ctx = &ctx.clone().rehearsing();
    let mut back = super::super::putting_back::everything(ctx, at, whose).await?;
    back.noted.extend(super::aside::leaving(ctx, plugin));
    Ok(back)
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
/// secrets, taken out of what `back` left too, its files as shipped, and the version its last
/// update replaced. What an act on it that was cut off kept is moved away, and `back` says so.
fn forget_kept(
    ctx: &Ctx,
    going: &Installed,
    kept: &[String],
    back: &mut crate::app::putting_back::Reversal,
) {
    forget_credentials(ctx, &going.plugin, kept);
    crate::settings::forgotten(ctx, going);
    forget_left(ctx, &going.plugin, &mut back.left);
    super::kept::forgotten(ctx, &going.plugin);
    back.noted
        .extend(super::aside::forgotten(ctx, &going.plugin));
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
pub(super) fn unfilled(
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
