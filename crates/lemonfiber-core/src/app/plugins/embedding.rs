//! A plugin the bundle installs, read from the tree this build carries.
//!
//! Its manifest and every file of its tree are written into a checkout of their own and
//! installed from there as any directory is, recorded as its repository at the revision
//! the bundle pins: nothing is fetched, and nothing about it passes the gates any other
//! install is held to.

use std::path::{Path, PathBuf};

use futures_util::future::BoxFuture;
use lemonfiber_bundled::{Pinned, Stage, PINNED};

use super::{fetching, holding, Consent, Errand, Installs, Register};
use crate::app::engine::Claim;
use crate::app::Ctx;
use crate::error::{Diagnose as _, Problem};

/// One part's act within a larger one, its type kept from the larger one's.
pub(crate) type Acting<'a> = BoxFuture<'a, Result<Installs, Box<Problem>>>;

/// Install the plugin `plugin` the bundle installs from the tree this build carries,
/// answering `consent`, for an act that holds the stack, with no guard moved beside it:
/// without its offer, the reading that names it.
///
/// # Errors
///
/// Every refusal an install makes.
pub(crate) fn from_this_build<'a>(
    ctx: &'a Ctx,
    claim: &'a Claim,
    plugin: &'a str,
    consent: Consent,
) -> Acting<'a> {
    let errand = Errand::Install { signers: &[] };
    Box::pin(async move { over(ctx, Some(claim), plugin, errand, &consent).await })
}

/// Update the installed plugin `plugin` to the tree this build carries of it, as
/// [`from_this_build`] installs it.
///
/// # Errors
///
/// Every refusal an update makes.
pub(crate) fn updated_from_this_build<'a>(
    ctx: &'a Ctx,
    claim: &'a Claim,
    plugin: &'a str,
    consent: Consent,
) -> Acting<'a> {
    let errand = Errand::Update {
        plugin,
        signers: &[],
    };
    Box::pin(async move { over(ctx, Some(claim), plugin, errand, &consent).await })
}

/// What installing `plugin` from the tree this build carries of it, or updating it to that
/// where `updating`, reads as. Nothing is acted on.
///
/// # Errors
///
/// Every refusal the reading of an install or an update makes.
pub(crate) fn read_from_this_build<'a>(
    ctx: &'a Ctx,
    plugin: &'a str,
    updating: bool,
) -> Acting<'a> {
    let errand = if updating {
        Errand::Update {
            plugin,
            signers: &[],
        }
    } else {
        Errand::Install { signers: &[] }
    };
    Box::pin(async move { over(ctx, None, plugin, errand, &Consent::default()).await })
}

/// Carry `errand` out over the tree this build carries of `plugin`, under `claim` where it
/// acts.
///
/// # Errors
///
/// Where this build carries none, where the record cannot be read, and every refusal the
/// errand makes.
async fn over(
    ctx: &Ctx,
    claim: Option<&Claim>,
    plugin: &str,
    errand: Errand<'_>,
    consent: &Consent,
) -> Result<Installs, Box<Problem>> {
    let held = super::read(ctx)?;
    let Some(pinned) = pinned(plugin) else {
        return Err(Box::new(super::cataloguing::not_catalogued(plugin)));
    };
    let ctx = ctx.clone().in_parts();
    embedded(&ctx, held, pinned, (errand, claim), consent).await
}

/// What installing the plugin `plugin` the bundle installs from the tree this build
/// carries reads as once every one of `before` is recorded beside what the record holds:
/// the reading an install made after them meets. Nothing is acted on.
///
/// # Errors
///
/// Where the record cannot be read, and every refusal an install's reading makes.
pub(crate) async fn read_after(
    ctx: &Ctx,
    plugin: &str,
    before: &[crate::plugin::Installed],
) -> Result<Installs, Box<Problem>> {
    let mut held = super::read(ctx)?;
    for one in before {
        held.record(one.clone()).unwrap_or_default();
    }
    let ctx = ctx.clone().in_parts();
    let source = crate::plugin::Source::Name(plugin.to_owned());
    let reading = Consent::default();
    let errand = Errand::Install { signers: &[] };
    let acting: Acting<'_> = Box::pin(super::sourced(&ctx, held, &source, errand, &reading));
    acting.await
}

/// The plugin `plugin` as this build pins it and an install would record it, where it pins
/// one.
pub(crate) fn as_this_build_pins(plugin: &str) -> Option<crate::plugin::Installed> {
    let manifest = lemonfiber_plugin::Manifest::from_toml(pinned(plugin)?.copy).ok()?;
    Some(crate::plugin::Installed::of(&manifest))
}

/// Every plugin the bundle installs or offers, as this build pins it and an install would
/// record it.
pub(crate) fn every_one_this_build_pins() -> Vec<crate::plugin::Installed> {
    PINNED
        .iter()
        .filter_map(|one| as_this_build_pins(one.first_party.plugin))
        .collect()
}

/// The plugin of this id the bundle installs or offers, where it pins one.
pub(super) fn pinned(id: &str) -> Option<&'static Pinned> {
    installed_among(PINNED, id)
}

/// The plugin of this id among `pins` installed through the plugin path: a part pinned as
/// installed, or a plugin the bundle offers.
fn installed_among<'a>(pins: &'a [Pinned], id: &str) -> Option<&'a Pinned> {
    pins.iter().find(|one| {
        one.first_party.plugin == id && matches!(one.stage, Some(Stage::Installed | Stage::Offered))
    })
}

/// Carry an errand out over `pinned`'s tree, written where a fetch would have checked it
/// out and removed again afterwards; under the claim beside it, where the act it is part of
/// holds the stack.
///
/// # Errors
///
/// Where there is nowhere to write it or it cannot be written, and every refusal the
/// errand makes over a directory.
pub(super) async fn embedded(
    ctx: &Ctx,
    held: Register,
    pinned: &Pinned,
    (errand, claim): (Errand<'_>, Option<&Claim>),
    consent: &Consent,
) -> Result<Installs, Box<Problem>> {
    let Some(into) = fetching::checkout(ctx, pinned.revision) else {
        return Err(Box::new(crate::config::store::Failure::Nowhere.problem()));
    };
    let outermost = outermost_missing(&into);
    if let Err(why) = written(&into, pinned) {
        taken_away(&into, &outermost);
        return Err(Box::new(fetching::unfetched(
            pinned.origin,
            &why.to_string(),
        )));
    }
    let keys: Vec<crate::plugin::Keyed> = pinned.keys.iter().map(keyed).collect();
    let from = fetching::Fetched {
        url: pinned.origin,
        commit: pinned.revision,
        vouched: None,
        pinned: Some(keys.as_slice()),
    };
    let result = match claim {
        Some(claim) => {
            holding::under(ctx, claim, held, (&into, Some(&from)), errand, consent).await
        }
        None => holding::carried(ctx, held, &into, Some(&from), errand, consent).await,
    };
    taken_away(&into, &outermost);
    result
}

/// One key the bundle's pin names, as an install checks an image against it.
fn keyed(key: &lemonfiber_bundled::Key) -> crate::plugin::Keyed {
    let signer = match key.signer {
        lemonfiber_bundled::Signer::Pem(pem) => crate::plugin::Signer::Pem {
            pem: pem.to_owned(),
        },
        lemonfiber_bundled::Signer::Identity {
            issuer,
            subject,
            repository,
        } => crate::plugin::Signer::Identity {
            issuer: issuer.to_owned(),
            subject: subject.to_owned(),
            repository: repository.to_owned(),
        },
    };
    crate::plugin::Keyed {
        service: key.service.to_owned(),
        signer,
    }
}

/// The outermost directory on the way to `into` that is not there yet.
fn outermost_missing(into: &Path) -> PathBuf {
    into.ancestors()
        .take_while(|dir| !dir.exists())
        .last()
        .unwrap_or(into)
        .to_path_buf()
}

/// `into` taken away, and each directory above it up to `outermost` the errand made,
/// where nothing else was written into it since.
fn taken_away(into: &Path, outermost: &Path) {
    let _ = std::fs::remove_dir_all(into);
    for dir in into
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(outermost))
    {
        if std::fs::remove_dir(dir).is_err() {
            break;
        }
    }
}

/// `pinned`'s manifest and tree, written into `into` made fresh.
fn written(into: &std::path::Path, pinned: &Pinned) -> std::io::Result<()> {
    fetching::made_fresh(into)?;
    std::fs::write(into.join(lemonfiber_bundle::MANIFEST), pinned.copy)?;
    for (path, bytes) in pinned.files {
        let at = into.join(path);
        std::fs::create_dir_all(at.parent().unwrap_or(into))?;
        std::fs::write(at, bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
