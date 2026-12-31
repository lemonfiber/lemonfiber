//! The value of a secret only the operator holds, entered for a service waiting for it:
//! only what is missing is taken, and what can be tried before it is kept, which may replace a
//! value held.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::NAMESPACED;
use lemonfiber_manifest::Manifest;

use crate::app::plugins::writing;
use crate::app::{Ctx, Entered};
use crate::config::paths::SECRETS;
use crate::error::codes::setting::{
    NOT_ENTERED, NOT_WAITED_FOR, NO_SUCH_SECRET, SECRET_HELD, UNWRITABLE_SECRET,
};
use crate::error::{Diagnose, Problem, Remedy};
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::model::{Reader, SecretEntered, SecretFrom, SettingsReport, Waiting, Wanted};
use crate::plugin::{Holding, Installed, Register, GIVING};

use super::changing::{released, REFUSING};
use super::readers;
use super::recorded::Recorded;
use super::secrets::Replacing;
use super::trying::{Proof, Tried};
use super::{listing, restarting, Keeping, Resolved, Source};

/// What holds a declared secret's value, where the operator does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Holder {
    /// lemonfiber mints it at install.
    Minted,
    /// A recipe of its plugin keeps what it captures.
    Recipe,
}

/// The entry of a secret as it was read, with nothing of it written.
struct Weighed {
    manifest: Manifest,
    register: Register,
    /// Every reference to the secret.
    reading: Vec<Reader>,
    /// The settings and secrets as they stand.
    resolved: Resolved,
    /// Every service held back now.
    before: Vec<Waiting>,
    /// What proves the secret, where it can be tried.
    proof: Option<Proof>,
}

/// Try `value` as `secret`, where it can be: the wait that needs nothing held. Nothing where
/// nothing tries it, and on a rehearsal.
///
/// # Errors
///
/// The refusal of the entry, or of a value that did not hold.
pub(super) async fn tried(
    ctx: &Ctx,
    secret: &str,
    value: &Entered,
) -> Result<Option<Tried>, Box<Problem>> {
    if ctx.dry_run {
        return Ok(None);
    }
    match weighed(ctx, secret, value)?.proof {
        Some(proof) => proof
            .tried(ctx, &BTreeMap::from([(secret, value)]))
            .await
            .map(Some),
        None => Ok(None),
    }
}

/// Whether `value` may be entered as `secret`, read from `ctx` with nothing written.
///
/// # Errors
///
/// The refusal naming the secret and why, or where the stack cannot be read.
fn weighed(ctx: &Ctx, secret: &str, value: &Entered) -> Result<Weighed, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    let register = crate::app::plugins::read(ctx)?;
    let installed = register.installed();
    let recorded = Recorded::of(ctx);
    let readers = readers::readers(&manifest, installed, &|name| {
        recorded.value(name).map(str::to_owned)
    });
    let Some(reading) = readers.secrets.get(secret) else {
        return Err(Box::new(no_such(secret)));
    };
    let reading = reading.clone();
    let resolved = Resolved::of(ctx, Some(&manifest), installed);
    let read = listing::secrets(ctx, &readers, Some(&manifest), installed, &resolved)
        .into_iter()
        .find(|one| one.name == secret);
    if read.as_ref().and_then(|one| one.from) == Some(SecretFrom::Granted) {
        return Err(Box::new(granted(secret)));
    }
    if let Some(holder) = holder(secret, &manifest, installed) {
        return Err(Box::new(not_entered(secret, holder)));
    }
    let proof = super::trying::proven_by(ctx, (&manifest, installed), &resolved, secret);
    let before = super::run::waiting(ctx, &manifest, installed);
    if proof.is_none() {
        let wanted = waited_for(&before, secret) || offered(installed, secret, &reading);
        only_missing(secret, read.is_some_and(|one| one.held), wanted)?;
    }
    writable(secret, value)?;
    Ok(Weighed {
        reading,
        resolved,
        before,
        proof,
        manifest,
        register,
    })
}

/// Enter `value` as `secret`, where an installed service reads it, only the operator holds
/// it, and either it holds no value and a service waits for it or an adapter runs without it,
/// or it can be tried and `tried` tried it with what is in force now: kept in
/// the secret store, journalled by the fingerprints of what it replaces and of itself, every
/// file reading it written again, and every running service reading it restarted with
/// every service it releases. A rehearsal says what it would come to and keeps nothing.
///
/// # Errors
///
/// The refusal naming the secret and why, where it is not one to enter or the value is not
/// one to hold; or where the stack, the store, the journal or a file cannot be read or
/// written.
pub(super) async fn carried_out(
    ctx: &Ctx,
    secret: &str,
    value: &Entered,
    tried: Option<&Tried>,
) -> Result<SettingsReport, Box<Problem>> {
    let Weighed {
        manifest,
        register,
        reading,
        resolved,
        before,
        proof,
    } = weighed(ctx, secret, value)?;
    let installed = register.installed();
    let given = BTreeMap::from([(secret, value)]);
    let tried = match &proof {
        Some(proof) if ctx.dry_run => Some(proof.said(ctx, &[secret])),
        Some(proof) => Some(proof.holds(ctx, &given, tried)?),
        None => None,
    };
    let after = super::run::waiting_after(ctx, &manifest, installed, &BTreeMap::new(), &[secret]);
    let (starts, deferred) =
        super::forming::parted(ctx, &manifest, installed, released(&before, &after)).await;
    let chosen = crate::app::targets::chosen_fillers(ctx);
    let resolved = resolved.entering(&[secret]);
    let overwrites = writing::regenerated(ctx, &manifest, &register, &chosen, &resolved)?;
    let reading_services: Vec<String> = reading
        .iter()
        .map(|reader| reader.service.clone())
        .filter(|service| !starts.contains(service))
        .collect();
    let (restarts, unread) = restarting::reading(ctx, &reading_services).await;
    let mut entering = SecretEntered {
        secret: secret.to_owned(),
        whose: readers::whose(secret),
        held: false,
        tried,
        restarts,
        starts,
        deferred,
        unrestarted: unread,
        proved: Vec::new(),
        stopped: Vec::new(),
        unstopped: Vec::new(),
        unchecked: Vec::new(),
        unasked: None,
        claimed: Vec::new(),
    };
    let addressed = [entering.restarts.clone(), entering.starts.clone()].concat();
    if ctx.dry_run {
        let rehearsed = crate::app::engine::first::rehearsed(ctx, &addressed).await;
        (entering.claimed, entering.proved, entering.unasked) =
            (rehearsed.claimed, rehearsed.proved, rehearsed.unasked);
    } else {
        let overwrites =
            writing::answered(ctx, &manifest, &register, &chosen, resolved, overwrites).await?;
        kept(ctx, secret, value, &overwrites)?;
        entering.held = true;
        let (unrestarted, first) = restarting::first_started(ctx, &addressed).await;
        entering.unrestarted = restarting::both(entering.unrestarted.take(), unrestarted);
        crate::app::engine::first::refused(&first)?;
        (
            entering.claimed,
            entering.proved,
            entering.stopped,
            entering.unstopped,
        ) = (first.claimed, first.proved, first.stopped, first.unstopped);
        entering.unasked = first.unasked;
        entering.unchecked = first.unchecked;
    }
    Ok(SettingsReport {
        entered: Some(entering),
        ..listing::report(ctx, &manifest, installed, None)
    })
}

/// Refuse `secret`, which nothing tries, where it `holds` a value already or none is `wanted`.
fn only_missing(secret: &str, holds: bool, wanted: bool) -> Result<(), Box<Problem>> {
    if holds {
        return Err(Box::new(held(secret)));
    }
    if wanted {
        Ok(())
    } else {
        Err(Box::new(not_waited_for(secret)))
    }
}

/// `value` kept as `secret`, the secret and each entry `overwrites` regenerates journalled
/// first, then each entry written over and every secrets file reading it written again.
fn kept(
    ctx: &Ctx,
    secret: &str,
    value: &Entered,
    overwrites: &[writing::Overwrite],
) -> Result<(), Box<Problem>> {
    let (Some(env), Some(paths)) = (
        ctx.settings.env_file.as_deref(),
        crate::app::targets::layout(ctx),
    ) else {
        return Err(Box::new(crate::config::store::Failure::Nowhere.problem()));
    };
    writing::unmoved(overwrites, REFUSING)?;
    let stamp = ctx.stamp();
    super::kept(
        &env.with_file_name(SECRETS),
        &[Keeping {
            name: secret,
            value: value.as_str(),
            from: Source::Operator,
            at: ctx.seconds(),
        }],
        ctx.seams.random.as_ref(),
        &|replaced| {
            let changes: Vec<Change> = replacing(replaced, stamp)
                .chain(
                    overwrites
                        .iter()
                        .map(|overwrite| overwrite.journalled(super::OPERATION, stamp)),
                )
                .collect();
            crate::app::recover::journalled(&paths.journal(), &changes)
        },
    )
    .map_err(|failure| Box::new(failure.problem()))?;
    writing::overwritten(ctx, overwrites, REFUSING)?;
    super::files::reread_now(ctx, &Holding::Store(secret.to_owned()))
}

/// Each of `replaced`, as the journal records it at `stamp`: by the fingerprints of what it
/// replaces and of itself.
pub(super) fn replacing(
    replaced: &[Replacing],
    stamp: Instant,
) -> impl Iterator<Item = Change> + '_ {
    replaced.iter().map(move |one| Change {
        at: stamp,
        operation: super::OPERATION.to_owned(),
        target: one.name.clone(),
        kind: Kind::Secret {
            name: one.name.clone(),
            from: Source::Operator.as_str().to_owned(),
            previous: one.previous.clone(),
            current: one.current.clone(),
            filed: None,
        },
    })
}

/// Refuse `value` for `secret` where it is empty or spans lines.
///
/// # Errors
///
/// The refusal, which never repeats the value.
pub(super) fn writable(secret: &str, value: &Entered) -> Result<(), Box<Problem>> {
    if value.as_str().is_empty() || !crate::config::env::is_one_line(value.as_str()) {
        return Err(Box::new(unwritable(secret)));
    }
    Ok(())
}

/// Whether a service in `waiting` waits for `secret`.
fn waited_for(waiting: &[crate::model::Waiting], secret: &str) -> bool {
    waiting.iter().any(|one| {
        one.wants
            .iter()
            .any(|want| matches!(want, Wanted::Secret { secret: wanted } if wanted == secret))
    })
}

/// Whether `secret` is one an adapter of `installed` runs without until it is given, and
/// one of `reading`, the references to it, is written under the settings as they stand.
fn offered(installed: &[Installed], secret: &str, reading: &[Reader]) -> bool {
    reading.iter().any(|reader| reader.met)
        && installed
            .iter()
            .any(|one| one.offered().any(|offered| offered.name == secret))
}

/// What holds `secret`'s value where the operator does not: lemonfiber, minting it, or a
/// recipe keeping what it captures; nothing where the operator enters it.
pub(super) fn holder(secret: &str, manifest: &Manifest, installed: &[Installed]) -> Option<Holder> {
    let (namespace, id) = secret.split_once(NAMESPACED)?;
    if let Some(one) = installed.iter().find(|one| one.plugin == namespace) {
        let declared = one
            .declared
            .secrets
            .iter()
            .find(|declared| declared.id == id)?;
        return if declared.minted {
            Some(Holder::Minted)
        } else if declared.captured {
            Some(Holder::Recipe)
        } else {
            None
        };
    }
    manifest
        .services
        .iter()
        .find(|service| service.id == namespace)?
        .secret
        .iter()
        .find(|declared| declared.id == id)
        .filter(|declared| declared.minted.is())
        .map(|_| Holder::Minted)
}

/// No installed service's environment names `secret`.
pub(super) fn no_such(secret: &str) -> Problem {
    Problem::new(
        NO_SUCH_SECRET,
        format!("No installed service reads a secret named {secret}"),
        "Nothing was changed. A value is entered only for a secret an installed service's \
         environment names.",
        Remedy::new("List the secrets, and the services held back for one")
            .with_detail("lemonfiber settings"),
    )
}

/// `secret` is held by `holder`, not entered by the operator.
fn not_entered(secret: &str, holder: Holder) -> Problem {
    let why = match holder {
        Holder::Minted => "lemonfiber mints it",
        Holder::Recipe => "a recipe of its plugin keeps it",
    };
    Problem::new(
        NOT_ENTERED,
        format!("{secret} is not entered by the operator: {why}"),
        "Nothing was changed. Only a secret only the operator holds is entered.",
        Remedy::new("Leave it to what holds it"),
    )
}

/// `secret` is another service's credential, granted to cross.
fn granted(secret: &str) -> Problem {
    Problem::new(
        NOT_ENTERED,
        format!("{secret} is not entered by the operator: it is another service's credential"),
        "Nothing was changed. A credential of another service crosses on a grant and is never \
         entered here.",
        Remedy::new("Grant it where it waits for a grant")
            .with_detail("lemonfiber credentials grant <plugin> <credential>"),
    )
}

/// `secret` already holds a value.
fn held(secret: &str) -> Problem {
    Problem::new(
        SECRET_HELD,
        format!("{secret} already holds a value"),
        "Nothing was changed. Nothing tries this one before it is kept, so entering it takes \
         only what is missing and replaces nothing.",
        Remedy::new("See how it is replaced, or that nothing replaces it")
            .with_detail(format!("lemonfiber credentials --rotate {secret}")),
    )
}

/// No service waits for `secret` now.
fn not_waited_for(secret: &str) -> Problem {
    Problem::new(
        NOT_WAITED_FOR,
        format!("No service is waiting for {secret}"),
        "Nothing was changed. A value is entered only for a secret a service waits for to \
         start, or one its adapter runs without, under the settings it is asked for.",
        Remedy::new("List the services held back, and what each waits for")
            .with_detail("lemonfiber settings"),
    )
}

/// The value entered for `secret` is empty or spans lines.
pub(super) fn unwritable(secret: &str) -> Problem {
    Problem::new(
        UNWRITABLE_SECRET,
        format!("The value entered for {secret} is empty or spans more than one line"),
        "Nothing was changed. A secret is held as one line.",
        Remedy::new("Enter it again, on one line").with_detail(format!("{GIVING} {secret}")),
    )
}
