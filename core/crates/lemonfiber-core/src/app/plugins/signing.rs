//! Each image a plugin pins, checked against who is named as signing it.

use std::collections::BTreeMap;

use crate::error::codes::plugin::{KEY_FOR_UNDECLARED, NAMED_KEY_UNREADABLE, UNSIGNED_AS_NAMED};
use crate::error::{Problem, Remedy, State};
use crate::plugin::{Keyed, Named, Signer, Vouch};

use super::super::Ctx;
use super::fetching::Fetched;

/// What each image `manifest` pins is vouched for, asked of the registry against the
/// keys and keyless identities named for it: those named for the service that runs it,
/// by its catalogue entry where the catalogue vouched for it or by its pin where the
/// bundle installs it, and otherwise the `signers` the operator named, for every image.
///
/// # Errors
///
/// Where an image carries a signature or an attestation that verifies against none of
/// those named, where a key named is not one this build reads, and where a key is named
/// for a service the plugin does not declare.
pub(super) async fn checked(
    ctx: &Ctx,
    manifest: &lemonfiber_plugin::Manifest,
    from: Option<&Fetched<'_>>,
    signers: &[Signer],
) -> Result<Vec<Vouch>, Box<Problem>> {
    let named = named(manifest, chosen(from, signers))?;
    let images = crate::plugin::signed_by(manifest, &named, ctx.seams.registry.as_ref()).await;
    match images.iter().find(|one| one.held.refuses()) {
        Some(refused) => Err(Box::new(unsigned(&manifest.plugin.id, refused))),
        None => Ok(images),
    }
}

/// Who is named as signing a plugin's images.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Naming<'a> {
    /// Keys named image by image, by whose naming it is.
    Each(&'a [Keyed], &'static str),
    /// Keys the operator named, for every image.
    Every(&'a [Signer]),
}

/// Who is named as signing a plugin's images: the keys its catalogue entry carries where
/// the catalogue vouched for it, or its pin where the bundle installs it, never widened
/// by the operator's, and otherwise the `signers` the operator named for their own source.
fn chosen<'a>(from: Option<&Fetched<'a>>, signers: &'a [Signer]) -> Naming<'a> {
    match (
        from.and_then(|fetched| fetched.vouched),
        from.and_then(|fetched| fetched.pinned),
    ) {
        (Some(vouched), _) => Naming::Each(&vouched.entry.keys, "catalogue"),
        (None, Some(pinned)) => Naming::Each(pinned, "bundle"),
        (None, None) => Naming::Every(signers),
    }
}

/// The keys `naming` names, read, and its keyless identities, by the id of each service
/// `manifest` declares, each called the plugin's key of whose naming it is and its place.
fn named(
    manifest: &lemonfiber_plugin::Manifest,
    naming: Naming<'_>,
) -> Result<BTreeMap<String, Named>, Box<Problem>> {
    let plugin = &manifest.plugin.id;
    let (each, whose): (Vec<(Option<&str>, &Signer)>, &str) = match naming {
        Naming::Each(keys, whose) => (
            keys.iter()
                .map(|one| (Some(one.service.as_str()), &one.signer))
                .collect(),
            whose,
        ),
        Naming::Every(signers) => (signers.iter().map(|one| (None, one)).collect(), "named"),
    };
    let mut named: BTreeMap<String, Named> = manifest
        .services
        .iter()
        .map(|service| (service.id.clone(), Named::default()))
        .collect();
    for (at, (service, signer)) in each.into_iter().enumerate() {
        let called = format!("{plugin}'s {whose} key {}", at + 1);
        let key = signer
            .key(&called)
            .transpose()
            .map_err(|unusable| Box::new(unreadable_key(plugin, &unusable)))?;
        let identity = signer.identity(&called);
        let into: Vec<&mut Named> = match service {
            Some(service) => match named.get_mut(service) {
                Some(one) => vec![one],
                None => return Err(Box::new(undeclared(plugin, &called, service))),
            },
            None => named.values_mut().collect(),
        };
        for one in into {
            one.keys.extend(key.clone());
            one.identities.extend(identity.clone());
        }
    }
    Ok(named)
}

/// An image whose signature holds against none of the keys named.
fn unsigned(plugin: &str, refused: &Vouch) -> Problem {
    Problem::new(
        UNSIGNED_AS_NAMED,
        format!(
            "The image {plugin}'s {} service runs is not signed by the keys named for it",
            refused.service
        ),
        "Nothing was installed and nothing was written.",
        Remedy::new("Take it up with whoever published the plugin or named its keys"),
    )
    .in_state(State::Guided)
    .with_detail(format!(
        "{}@{}: {}",
        refused.image,
        refused.digest,
        refused.held.why()
    ))
}

/// A key, `called`, named for the image of `service`, which `plugin` does not declare.
fn undeclared(plugin: &str, called: &str, service: &str) -> Problem {
    Problem::new(
        KEY_FOR_UNDECLARED,
        format!("{called} is named for service {service}, which {plugin} does not declare"),
        "Nothing was installed and nothing was written.",
        Remedy::new("Take it up with whoever named the plugin's keys"),
    )
    .in_state(State::Guided)
}

/// A key named for `plugin` that this build cannot read.
fn unreadable_key(plugin: &str, unusable: &crate::plugin::Unusable) -> Problem {
    Problem::new(
        NAMED_KEY_UNREADABLE,
        format!("A key named for {plugin} is not one lemonfiber can read"),
        "Nothing was installed and nothing was written.",
        Remedy::new("Take it up with whoever named the plugin's keys"),
    )
    .in_state(State::Guided)
    .with_detail(unusable.to_string())
}

#[cfg(test)]
mod tests;
