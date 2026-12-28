//! Whether an update of a plugin can be undone, asked before anything stops.

use std::path::PathBuf;

use lemonfiber_manifest::Manifest;

use super::super::aside::{self, Aside, Returning};
use super::refused::cannot;
use crate::app::Ctx;
use crate::config::REACH_REGISTRY_KEY;
use crate::error::Problem;
use crate::journal::{Change, Kind};
use crate::plugin::{Grant, Installed, Register, Update};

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
    /// Each image it runs that is not on this machine.
    pub(super) missing: Vec<String>,
    /// The account the swap fills in.
    pub(super) account: Update,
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
    let stack = crate::app::project::directory(ctx)
        .ok_or_else(|| cannot(change, "This machine has no stack directory", SETUP))?;
    crate::app::project::unedited(ctx)?;
    let running = ctx.seams.engine.list(&ctx.settings.project).await;
    running.map_err(|why| {
        let why = sentence(&crate::settings::unread(&why));
        cannot(change, &why, "Start the container engine, then ask again")
    })?;
    if let Some(name) = aside::only_held_in_data(ctx, &returning) {
        return Err(cannot(
            change,
            &format!(
                "{name} was replaced after the update, and only the data that would go back \
                 holds the older one, so nothing could sign in with the one held now"
            ),
            "Undo that replacement first, then undo the update",
        ));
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
    let missing = missing(ctx, change, &would).await?;
    let wiring = super::super::standing::standing(ctx, &stack_manifest, &without, &would);
    let mut account =
        super::super::updating::started(&now, &would, &manifest, Vec::new(), wiring, Vec::new());
    account.install.waiting =
        super::super::standing::waiting(ctx, &stack_manifest, without.installed(), &would);
    Ok(Judged {
        held,
        now,
        would,
        aside,
        at,
        manifest,
        stack,
        stack_manifest,
        missing,
        account,
    })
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
    let from_source = format!(
        "Install the version you want with lemonfiber plugin update {plugin} and its source"
    );
    let Some(now) = held.holds(plugin) else {
        return Err(cannot(
            change,
            &format!("{plugin} is not installed any more"),
            "Install it from its source",
        ));
    };
    let kept = aside::earlier(ctx, plugin, change.at)
        .filter(|(aside, _)| now.installed_at == aside.to.installed_at);
    let Some((aside, at)) = kept else {
        return Err(cannot(
            change,
            "The version before it is not kept, or a later update of it stands: one version is \
             kept for each plugin, the one its last update replaced",
            from_source,
        ));
    };
    let withdrawn = crate::plugin::first_party::behind(&aside.was).and_then(|one| one.withdrawn);
    if let Some(why) = withdrawn {
        let version = &aside.was.version;
        let why = format!("{plugin} {version} was withdrawn: {why}");
        return Err(cannot(change, &why, from_source));
    }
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
                change,
                "What was kept of the version before it is not what was installed",
                "Install that version from its source",
            )
        })
}

/// The grants the version coming back holds, `now` being the one that goes and `without` the
/// record without either: of what it asks, each `now` holds that the update did not give,
/// and each the update ended that nothing ended since.
fn granted(
    ctx: &Ctx,
    update: &Change,
    stack: &Manifest,
    (without, now, would): (&Register, &Installed, &Installed),
) -> Vec<Grant> {
    let journal = crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .unwrap_or_default();
    let of_the_update = |give: bool| -> Vec<Grant> {
        journal
            .changes()
            .iter()
            .filter(|change| change.at == update.at && change.operation == update.operation)
            .filter_map(|change| match &change.kind {
                Kind::Granted { grant, given, .. } if *given == give => Some(grant.clone()),
                _ => None,
            })
            .collect()
    };
    let (given, ended) = (of_the_update(true), of_the_update(false));
    let trusted = crate::plugin::first_party::TRUSTED;
    let asked = super::super::granting::asked(ctx, stack, without.installed(), would, trusted);
    again(&asked, &now.granted, (&given, &ended))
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

/// Each image `would` runs that is not on this machine.
///
/// # Errors
///
/// Where one is missing and may not be fetched, or the engine did not say.
async fn missing(
    ctx: &Ctx,
    change: &Change,
    would: &Installed,
) -> Result<Vec<String>, Box<Problem>> {
    let mut missing = Vec::new();
    for placed in &would.services {
        let image = format!("{}@{}", placed.image, placed.digest);
        match ctx.seams.images.identified(&image).await {
            Ok(Some(_)) => {}
            Ok(None) => missing.push(image),
            Err(why) => {
                let why = format!("Whether {image} is on this machine could not be read: {why}");
                return Err(cannot(
                    change,
                    &why,
                    "Start the container engine, then ask again",
                ));
            }
        }
    }
    if missing.is_empty() || ctx.settings.reaching.allows(REACH_REGISTRY_KEY) {
        return Ok(missing);
    }
    Err(cannot(
        change,
        &format!(
            "{} is not on this machine any more, and {REACH_REGISTRY_KEY} says not to fetch it",
            missing.join(" and ")
        ),
        format!("Set {REACH_REGISTRY_KEY} to on, then ask again"),
    ))
}

/// Fetch each of `missing` by its digest, while everything still runs.
///
/// # Errors
///
/// Where one could not be fetched, with nothing changed.
pub(super) async fn fetched(
    ctx: &Ctx,
    change: &Change,
    missing: &[String],
) -> Result<(), Box<Problem>> {
    for image in missing {
        let mut command = ctx.settings.docker.command();
        command.extend(["pull".to_owned(), image.clone()]);
        if let Err(why) = super::super::proving::fetched(ctx, &command).await {
            return Err(cannot(
                change,
                &format!("{image} could not be fetched: {why}"),
                "Check this machine reaches its registry, then ask again",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
