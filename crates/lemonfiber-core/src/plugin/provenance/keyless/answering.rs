//! What a named keyless identity makes of what a registry answered about one image: its
//! Sigstore attestations, and its cosign keyless signatures.

use lemonfiber_ports::registry::{Image, Offered, Unanswerable};

use super::super::{unanswered, Provenance};

/// A Sigstore keyless identity named for a plugin's images, and what an answer calls it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// What it is called, which is what an answer names.
    pub named: String,
    /// The OIDC issuer.
    pub issuer: String,
    /// The subject the certificate names.
    pub subject: String,
}

/// What this build makes of the Sigstore bundles a registry answered for one image,
/// against `identities`: signed by the first identity one of them holds for, refused where
/// one is offered and none holds, and unproven where nothing could be checked.
#[must_use]
pub fn attested_by(
    image: &Image,
    answer: &Result<Vec<String>, Unanswerable>,
    identities: &[Identity],
) -> Provenance {
    let bundles = answer.as_ref().map(|bundles| bundles.iter().collect());
    answered(
        image,
        &bundles,
        identities,
        ("attestation", |bundle, identity| {
            super::attested(bundle, &image.digest, &identity.issuer, &identity.subject)
        }),
    )
}

/// What this build makes of the keyless signatures among those a registry answered for
/// one image, against `identities`, as [`attested_by`] makes of its attestations.
#[must_use]
pub fn certified_by(
    image: &Image,
    answer: &Result<Vec<Offered>, Unanswerable>,
    identities: &[Identity],
) -> Provenance {
    let keyless = answer.as_ref().map(|offered| {
        offered
            .iter()
            .filter(|one| one.certified.is_some())
            .collect()
    });
    let root = super::trusted();
    answered(
        image,
        &keyless,
        identities,
        ("keyless signature", |offered, identity| {
            let root = root.as_ref().map_err(Clone::clone)?;
            super::signed::certified(
                root,
                offered,
                &image.digest,
                (&identity.issuer, &identity.subject),
            )
        }),
    )
}

/// What `offered`, each a `what`, makes of `image` against `identities`, by `check`.
fn answered<T>(
    image: &Image,
    offered: &Result<Vec<&T>, &Unanswerable>,
    identities: &[Identity],
    (what, check): (&str, impl Fn(&T, &Identity) -> Result<(), String>),
) -> Provenance {
    let offered = match offered {
        Err(unanswerable) => return unanswered(unanswerable),
        Ok(offered) => offered,
    };
    if offered.is_empty() {
        return Provenance::Unproven {
            why: format!(
                "{} offers no {what} for {}; its publisher has made no claim about it \
                 through one",
                image.repository, image.digest
            ),
        };
    }
    if identities.is_empty() {
        return Provenance::Unproven {
            why: format!(
                "{} offers {} {what}(s) for {} and no identity is named to check one \
                 against, so nothing has been established",
                image.repository,
                offered.len(),
                image.digest
            ),
        };
    }
    let mut faults = Vec::new();
    for (at, one) in offered.iter().enumerate() {
        for identity in identities {
            match check(*one, identity) {
                Ok(()) => {
                    return Provenance::Signed {
                        by: identity.named.clone(),
                    }
                }
                Err(why) => faults.push(format!("{what} {at} as {}: {why}", identity.named)),
            }
        }
    }
    Provenance::Refused {
        why: format!(
            "no {what} {} offers for {} holds: {}",
            image.repository,
            image.digest,
            faults.join("; ")
        ),
    }
}
