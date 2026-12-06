//! Each image a plugin pins, checked against who is named as signing it.

use crate::error::codes::plugin::{NAMED_KEY_UNREADABLE, UNSIGNED_AS_NAMED};
use crate::error::{Problem, Remedy, State};
use crate::plugin::{Key, Provenance, Signer, Vouch};

use super::super::Ctx;
use super::fetching::Fetched;

/// What each image `manifest` pins is vouched for, asked of the registry against the
/// keys named for it: those its catalogue entry carries where the catalogue vouched for
/// it, and otherwise the `signers` the operator named.
///
/// # Errors
///
/// Where an image carries a signature that verifies against none of the keys named,
/// and where a key named is not one this build reads.
pub(super) async fn checked(
    ctx: &Ctx,
    manifest: &lemonfiber_plugin::Manifest,
    from: Option<&Fetched<'_>>,
    signers: &[Signer],
) -> Result<Vec<Vouch>, Box<Problem>> {
    let plugin = &manifest.plugin.id;
    let (signers, whose) = chosen(from, signers);
    let keys = named(plugin, signers, whose)?;
    let images = crate::plugin::signed_by(manifest, &keys, ctx.seams.registry.as_ref()).await;
    if signers.iter().any(Signer::is_identity) {
        return Ok(images.into_iter().map(unchecked).collect());
    }
    match images.iter().find(|one| one.held.refuses()) {
        Some(refused) => Err(Box::new(unsigned(plugin, refused))),
        None => Ok(images),
    }
}

/// `one`, where a keyless identity is named beside its keys: a signature no named key
/// made may be the identity's, which lemonfiber does not check, so it establishes
/// nothing rather than refusing.
fn unchecked(one: Vouch) -> Vouch {
    match one.held {
        Provenance::Refused { why } => Vouch {
            held: Provenance::Unproven {
                why: format!(
                    "{why}; a keyless identity is named for it, which lemonfiber does not \
                     check, so nothing is established"
                ),
            },
            ..one
        },
        _ => one,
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

/// The PEM keys among `signers`, read, each called `plugin`'s `whose` key and its place.
fn named(plugin: &str, signers: &[Signer], whose: &str) -> Result<Vec<Key>, Box<Problem>> {
    signers
        .iter()
        .enumerate()
        .filter_map(|(at, signer)| signer.key(&format!("{plugin}'s {whose} key {}", at + 1)))
        .collect::<Result<Vec<Key>, _>>()
        .map_err(|unusable| Box::new(unreadable_key(plugin, &unusable)))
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
