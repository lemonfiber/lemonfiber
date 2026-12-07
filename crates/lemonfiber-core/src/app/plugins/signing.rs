//! Each image a plugin pins, checked against who is named as signing it.

use crate::error::codes::plugin::{NAMED_KEY_UNREADABLE, UNSIGNED_AS_NAMED};
use crate::error::{Problem, Remedy, State};
use crate::plugin::{Identity, Key, Signer, Vouch};

use super::super::Ctx;
use super::fetching::Fetched;

/// What each image `manifest` pins is vouched for, asked of the registry against the
/// keys and keyless identities named for it: those its catalogue entry carries where the
/// catalogue vouched for it, and otherwise the `signers` the operator named.
///
/// # Errors
///
/// Where an image carries a signature or an attestation that verifies against none of
/// those named, and where a key named is not one this build reads.
pub(super) async fn checked(
    ctx: &Ctx,
    manifest: &lemonfiber_plugin::Manifest,
    from: Option<&Fetched<'_>>,
    signers: &[Signer],
) -> Result<Vec<Vouch>, Box<Problem>> {
    let plugin = &manifest.plugin.id;
    let (signers, whose) = chosen(from, signers);
    let (keys, identities) = named(plugin, signers, whose)?;
    let images =
        crate::plugin::signed_by(manifest, (&keys, &identities), ctx.seams.registry.as_ref()).await;
    match images.iter().find(|one| one.held.refuses()) {
        Some(refused) => Err(Box::new(unsigned(plugin, refused))),
        None => Ok(images),
    }
}

/// Who is named as signing a plugin's images, and whose naming it is: the keys its
/// catalogue entry carries where the catalogue vouched for it, never widened by the
/// operator's, and otherwise the `signers` the operator named for their own source.
fn chosen<'a>(from: Option<&Fetched<'a>>, signers: &'a [Signer]) -> (&'a [Signer], &'static str) {
    match from.and_then(|fetched| fetched.vouched) {
        Some(vouched) => (vouched.entry.keys.as_slice(), "catalogue"),
        None => (signers, "named"),
    }
}

/// The PEM keys among `signers`, read, and the keyless identities among them, each called
/// `plugin`'s `whose` key and its place.
fn named(
    plugin: &str,
    signers: &[Signer],
    whose: &str,
) -> Result<(Vec<Key>, Vec<Identity>), Box<Problem>> {
    let called = |at: usize| format!("{plugin}'s {whose} key {}", at + 1);
    let keys = signers
        .iter()
        .enumerate()
        .filter_map(|(at, signer)| signer.key(&called(at)))
        .collect::<Result<Vec<Key>, _>>()
        .map_err(|unusable| Box::new(unreadable_key(plugin, &unusable)))?;
    let identities = signers
        .iter()
        .enumerate()
        .filter_map(|(at, signer)| signer.identity(&called(at)))
        .collect();
    Ok((keys, identities))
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
