//! Whether an update of a plugin can be undone, asked before anything stops.

use std::collections::BTreeSet;
use std::path::PathBuf;

use lemonfiber_manifest::Manifest;

use super::super::aside::{self, Aside, Returning};
use super::refused::{cannot, from_source, replaced_since, withdrawn_since};
use crate::app::putting_back::Noted;
use crate::app::staying::{elsewhere, held_elsewhere};
use crate::app::Ctx;
use crate::config::REACH_REGISTRY_KEY;
use crate::error::Problem;
use crate::journal::{Change, Kind};
use crate::plugin::{Grant, Installed, Register, Update};
use crate::wiring::{asks_for, Wired};

/// Everything undoing an update is made with.
pub(super) struct Judged {
    /// The record as it stands.
    pub(super) held: Register,
    /// The version installed.
    pub(super) now: Installed,
    /// The version that comes back, with the grants it holds then.
    pub(super) would: Installed,
    /// What was kept of it.
    pub(super) aside: Aside,
    /// Where that is.
    pub(super) at: PathBuf,
    /// Its manifest.
    pub(super) manifest: lemonfiber_plugin::Manifest,
    /// Where the stack is.
    pub(super) stack: PathBuf,
    /// The stack's manifest.
    pub(super) stack_manifest: Manifest,
    /// The account the swap fills in.
    pub(super) account: Update,
    /// What is said of who is signed in where, once its data is back.
    pub(super) said: Vec<Noted>,
    /// What is said of each capability nothing fills once the earlier version is on.
    pub(super) leaves: Vec<Noted>,
    /// What is said of everything that stops for it, and of whose accounts it switches off.
    pub(super) stops: Vec<Noted>,
}

/// Judge undoing the update `change` says.
///
/// # Errors
///
/// Why it cannot be undone, with nothing changed.
pub(super) async fn judged(ctx: &Ctx, change: &Change) -> Result<Judged, Box<Problem>> {
    let held = super::super::read(ctx)?;
    let (now, aside, at) = kept(ctx, change, &held)?;
    let returning = Returning {
        aside: &aside,
        at: &at,
    };
    let manifest = shipped(change, &returning)?;
    let homeless = cannot(&change.target, "This machine has no stack directory", SETUP);
    let stack = crate::app::project::directory(ctx).ok_or(homeless)?;
    crate::app::project::unedited(ctx)?;
    let running = ctx.seams.engine.list(&ctx.settings.project).await;
    running.map_err(|why| {
        let why = sentence(&crate::settings::unread(&why));
        cannot(
            &change.target,
            &why,
            "Start the container engine, then ask again",
        )
    })?;
    if let Some(name) = aside::only_held_in_data(ctx, &returning) {
        let returnable = aside::one_change_away(ctx, &returning, &name);
        return Err(replaced_since(&change.target, &name, returnable));
    }
    let mut without = held.clone();
    without.forget(&now.plugin);
    let stack_manifest = super::super::writing::stack_manifest(ctx)?;
    let mut would = aside.was.clone();
    let served = crate::seed::run::served(ctx).await;
    super::super::colliding::apart(&would, without.installed())?;
    super::super::forming::declared(&would, &stack_manifest)?;
    super::super::occupied::unoccupied(ctx, &would, without.installed(), &served)?;
    would.granted = granted(ctx, change, &stack_manifest, (&without, &now, &would));
    fetchable(ctx, change, &would).await?;
    super::super::updating::staying(ctx, &returning, &stack_manifest).await?;
    let wiring = super::super::standing::standing(ctx, &stack_manifest, (&held, &without), &would);
    let mut account =
        super::super::updating::started(&now, &would, &manifest, Vec::new(), wiring, Vec::new());
    account.install.waiting =
        super::super::standing::waiting(ctx, &stack_manifest, without.installed(), &would);
    let said = signed_in(ctx, &returning);
    let leaves = leaving(
        (&now, &would),
        (without.installed(), &stack_manifest),
        &crate::app::targets::chosen_fillers(ctx),
    );
    account.install.restarts =
        super::super::interrupting::restarts(ctx, &would, Some(&now), &account.install.waiting)
            .await;
    let doors = (&stack_manifest, held.installed());
    let mut stops = stopping((&now, &returning), &account.install.restarts);
    stops.extend(super::super::updating::closing(ctx, &returning, doors).await);
    Ok(Judged {
        held,
        now,
        would,
        aside,
        at,
        manifest,
        stack,
        stack_manifest,
        account,
        said,
        leaves,
        stops,
    })
}

/// What is said of each service that stops while `returning` takes the place of `now`: `now`'s
/// own, each the stack runs itself in whose place it stands, and each of `restarts`, which
/// starts again with it.
fn stopping((now, returning): (&Installed, &Returning<'_>), restarts: &[String]) -> Vec<Noted> {
    let own = super::super::offering::stopping(now);
    let taken = aside::taken_back(now, returning);
    let version = &returning.aside.was.version;
    [
        (own, format!("stopped until {version} is on")),
        (
            taken,
            format!("stopped, since {} {version} runs in its place", now.plugin),
        ),
        (
            restarts.to_vec(),
            "stopped and started again with it".to_owned(),
        ),
    ]
    .into_iter()
    .filter(|(services, _)| !services.is_empty())
    .map(|(services, until)| Noted {
        because: format!("{}: {until}", services.join(", ")),
        target: services.join(", "),
    })
    .collect()
}

/// What is said of each capability `now` fills that nothing would once `would` is on instead,
/// beside what else is installed and the stack's own services, with everything that asks for
/// it as `chosen` settles them.
fn leaving(
    (now, would): (&Installed, &Installed),
    (beside, stack): (&[Installed], &Manifest),
    chosen: &crate::wiring::Chosen,
) -> Vec<Noted> {
    let mut standing = beside.to_vec();
    standing.push(now.clone());
    let wired = crate::wiring::settle(stack, &standing, chosen);
    super::super::removing::unfilled(now, beside, &stack.services)
        .into_iter()
        .map(|one| one.capability)
        .filter(|capability| !would.provides.contains(capability))
        .map(|capability| {
            let askers = askers(&capability, &wired, (now, would));
            let without = if askers.is_empty() {
                "whatever asks for it goes without until something fills it again".to_owned()
            } else {
                let askers: Vec<&str> = askers.into_iter().collect();
                format!(
                    "until something fills it again, these go without it: {}",
                    askers.join(", ")
                )
            };
            Noted {
                because: format!(
                    "nothing fills {capability} once {} is on {}, so {without}",
                    would.plugin, would.version
                ),
                target: capability,
            }
        })
        .collect()
}

/// Each service that asks for `capability` once `would` is on in place of `now`: whatever else
/// asks for it in `wired`, and each of `would`'s own that does.
fn askers<'a>(
    capability: &str,
    wired: &'a [Wired],
    (now, would): (&Installed, &'a Installed),
) -> BTreeSet<&'a str> {
    let own = would.services.iter().filter(|placed| {
        let asks = placed.asking();
        asks.iter().any(|ask| ask.capability == capability)
    });
    wired
        .iter()
        .filter(|one| asks_for(one, capability))
        .map(|one| one.by.as_str())
        .filter(|by| now.services.iter().all(|placed| placed.service != *by))
        .chain(own.map(|placed| placed.service.as_str()))
        .collect()
}

/// What is said of each sign-in outside the stack that goes back with the data `returning`
/// holds: of the accounts held elsewhere, and of each value a recipe captured since.
fn signed_in(ctx: &Ctx, returning: &Returning<'_>) -> Vec<Noted> {
    let was = &returning.aside.was;
    let accounts = held_elsewhere(was).map(|host| elsewhere(&was.plugin, host));
    let captured = aside::captured_since(ctx, returning)
        .into_iter()
        .map(|(name, service)| Noted {
            because: format!(
                "{service} gave another value since its data was copied and is back on the one \
                 it had then: signing in again on {service}'s own page gives a new one, and an \
                 older one that must not count any more has to be revoked where it was given \
                 out, which this does not do"
            ),
            target: name,
        });
    accounts.into_iter().chain(captured).collect()
}

/// What to do where setup never ran.
const SETUP: &str = "Run lemonfiber setup first";

/// `why` with its first letter a capital.
fn sentence(why: &str) -> String {
    let mut letters = why.chars();
    letters
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().collect())
        + letters.as_str()
}

/// The version installed, and the one the update `change` says took off, with where it is
/// kept.
///
/// # Errors
///
/// Where the plugin is not installed as that update left it, or that version is not kept.
fn kept(
    ctx: &Ctx,
    change: &Change,
    held: &Register,
) -> Result<(Installed, Aside, PathBuf), Box<Problem>> {
    let plugin = change.target.as_str();
    let Some(now) = held.holds(plugin) else {
        return Err(cannot(
            &change.target,
            &format!("{plugin} is not installed any more"),
            "Install it from its source",
        ));
    };
    aside::readable(ctx, plugin).map_err(|why| {
        let why = why.meaning.trim_end_matches('.').to_owned();
        cannot(
            plugin,
            &format!("What was kept of the version before it cannot be read. {why}"),
            from_source(plugin),
        )
    })?;
    let kept = aside::earlier(ctx, plugin, change.at)
        .filter(|(aside, _)| now.installed_at == aside.to.installed_at);
    let Some((aside, at)) = kept else {
        return Err(cannot(
            &change.target,
            "The version before it is not kept, or a later update of it stands: one version is \
             kept for each plugin, the one its last update replaced",
            from_source(plugin),
        ));
    };
    let withdrawn = crate::plugin::first_party::behind(&aside.was).and_then(|one| one.withdrawn);
    withdrawn_since(change, &aside.was, withdrawn)?;
    Ok((now.clone(), aside, at))
}

/// The manifest of the version `returning` holds.
///
/// # Errors
///
/// Where it is not the one that was installed, or cannot be read.
fn shipped(
    change: &Change,
    returning: &Returning<'_>,
) -> Result<lemonfiber_plugin::Manifest, Box<Problem>> {
    crate::plugin::read_digested(&returning.shipped())
        .ok()
        .filter(|read| read.digest == returning.aside.was.manifest)
        .map(|read| read.manifest)
        .ok_or_else(|| {
            cannot(
                &change.target,
                "What was kept of the version before it is not what was installed",
                "Install that version from its source",
            )
        })
}

/// The grants the version coming back holds, `now` being the one that goes and `without` the
/// record without either: of what it asks, each `now` holds that the update did not give,
/// and each the update ended, but one letting a service reach the core where the operator has
/// withdrawn the plugin's approval for that since.
fn granted(
    ctx: &Ctx,
    update: &Change,
    stack: &Manifest,
    (without, now, would): (&Register, &Installed, &Installed),
) -> Vec<Grant> {
    let journal = crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .unwrap_or_default();
    let given = moved(journal.changes(), update, true);
    let ended = ended(journal.changes(), update);
    let trusted = crate::plugin::first_party::TRUSTED;
    let asked = super::super::granting::asked(ctx, stack, without.installed(), would, trusted);
    again(&asked, &now.granted, (&given, &ended))
}

/// Each grant that `update` gave, or each it ended where not `give`, as `changes` say.
fn moved(changes: &[Change], update: &Change, give: bool) -> Vec<Grant> {
    changes
        .iter()
        .filter(|change| change.at == update.at && change.operation == update.operation)
        .filter_map(|change| match &change.kind {
            Kind::Granted { grant, given, .. } if *given == give => Some(grant.clone()),
            _ => None,
        })
        .collect()
}

/// Each grant that `update` ended and its undo gives back, as `changes` say: none letting a
/// service reach the core where that approval was withdrawn since.
fn ended(changes: &[Change], update: &Change) -> Vec<Grant> {
    let is_over = is_withdrawn(changes, update);
    let mut ended = moved(changes, update, false);
    ended.retain(|grant| !is_over || grant.reaching().is_none());
    ended
}

/// Whether the last word on the core that `changes` hold of `update`'s plugin after `update` ended
/// its approval: one approval covers every service of the plugin.
fn is_withdrawn(changes: &[Change], update: &Change) -> bool {
    let after = changes.iter().rev().take_while(|change| *change != update);
    after
        .filter(|change| change.operation == update.operation)
        .find_map(|change| match &change.kind {
            Kind::Granted { grant, given, .. } => grant.reaching().map(|_| !given),
            _ => None,
        })
        .unwrap_or(false)
}

/// Of `asked`, what the version coming back is granted: each `held` that the update did not
/// give, and each the update ended.
fn again(asked: &[Grant], held: &[Grant], (given, ended): (&[Grant], &[Grant])) -> Vec<Grant> {
    let alike = |grants: &[Grant], one: &Grant| grants.iter().find(|it| it.alike(one)).cloned();
    asked
        .iter()
        .filter_map(|one| {
            alike(held, one)
                .filter(|_| alike(given, one).is_none())
                .or_else(|| alike(ended, one))
        })
        .collect()
}

/// Whether each image `would` runs is on this machine, or may be fetched.
///
/// # Errors
///
/// Where one is missing and may not be fetched, or the engine did not say.
async fn fetchable(ctx: &Ctx, change: &Change, would: &Installed) -> Result<(), Box<Problem>> {
    let mut missing = Vec::new();
    for placed in &would.services {
        let image = format!("{}@{}", placed.image, placed.digest);
        match ctx.seams.images.identified(&image).await {
            Ok(Some(_)) => {}
            Ok(None) => missing.push(image),
            Err(why) => {
                let why = format!("Whether {image} is on this machine could not be read: {why}");
                return Err(cannot(
                    &change.target,
                    &why,
                    "Start the container engine, then ask again",
                ));
            }
        }
    }
    if missing.is_empty() || ctx.settings.reaching.allows(REACH_REGISTRY_KEY) {
        return Ok(());
    }
    Err(cannot(
        &change.target,
        &format!(
            "{} is not on this machine any more, and {REACH_REGISTRY_KEY} says not to fetch it",
            missing.join(" and ")
        ),
        format!("Set {REACH_REGISTRY_KEY} to on, then ask again"),
    ))
}

#[cfg(test)]
mod tests;
