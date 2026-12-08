//! Whether anybody has said an image is theirs, and whether that holds.
//!
//! Three answers and never two. An image whose signature verifies is **signed**; one
//! nobody signed is **unproven**; one carrying a signature that does not hold is
//! **refused**. The middle answer is the one that has to keep its own name: a
//! publisher who never signed anything has made no claim, and a claim that did not
//! check out is a different fact — an operator deciding whether to proceed needs to
//! tell them apart, and collapsing the two into a boolean loses exactly that.
//!
//! **Nothing here reaches a registry.** What the registry said arrives as an answer
//! already given, so every way of not knowing can be put in front of this without a
//! network: an outage, a repository nobody may look in, an empty answer, a payload
//! about another image, a signature that does not verify, and no key to check one
//! against.
//!
//! **Unproven is the floor, and it is a floor rather than a default.** Every way of
//! failing to establish something lands there, and `Signed` is produced only after a
//! check has verified something: a key's signature over a payload naming this digest, or
//! a keyless signature or Sigstore attestation about it as a named keyless identity's.
//! A verification that passed over an empty answer would be the worst instance of the
//! cheapest mistake in this repository, so the empty answer is written out as its own
//! arm rather than falling through anything.
//!
//! **Asked by `lemonfiber plugin provenance` and by every install.** The read is asked
//! against the keys an operator names on the command line; an install, against the keys
//! named for each image — by the catalogue's verified index, the bundle's pin, or else the
//! operator — and refuses where an image's signature holds against none of them.

use lemonfiber_ports::registry::{Image, Offered, Unanswerable};
use ring::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_ASN1};
use serde::{Deserialize, Serialize};

mod based;
mod keyless;

pub use based::{based, Based, Basis};
pub use keyless::{attested_by, certified_by, Identity};

/// What an SPKI-wrapped P-256 public key carries before the point itself.
///
/// Fixed for this curve, so the parse is a length and a prefix rather than a DER
/// reader. A key that is not this shape is refused naming what was expected, which
/// is a better answer than a partial parse of something else.
pub(crate) const P256_SPKI_PREFIX: &[u8] = &[
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];

/// An uncompressed point: the tag byte and the two coordinates.
const P256_POINT: usize = 65;

/// What lemonfiber makes of an image's provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "provenance", rename_all = "kebab-case")]
pub enum Provenance {
    /// A signature over a payload naming this digest verified against a held key.
    Signed {
        /// Which key it verified against, so the answer names what was trusted.
        by: String,
    },
    /// Nothing was established, and nothing follows from it either way.
    Unproven {
        /// What stopped it being established.
        why: String,
    },
    /// A signature is offered and it does not hold.
    Refused {
        /// Every way it does not.
        why: String,
    },
}

impl Provenance {
    /// Whether this is the one answer that says somebody vouched for the image.
    ///
    /// Read rather than recomputed by each surface: *unproven is not verified* is one
    /// rule, and a second copy of it is free to disagree with this one.
    #[must_use]
    pub const fn is_signed(&self) -> bool {
        matches!(self, Self::Signed { .. })
    }

    /// Whether this stops an install.
    #[must_use]
    pub const fn refuses(&self) -> bool {
        matches!(self, Self::Refused { .. })
    }

    /// What it rests on: the key it verified against, or why nothing was established
    /// or why it does not hold.
    #[must_use]
    pub fn why(&self) -> &str {
        match self {
            Self::Signed { by } => by,
            Self::Unproven { why } | Self::Refused { why } => why,
        }
    }

    /// The word a report uses for it.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Signed { .. } => "signed",
            Self::Unproven { .. } => "unproven",
            Self::Refused { .. } => "refused",
        }
    }
}

/// One key an operator holds, and the name they know it by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// What the operator calls it, which is what an answer names.
    pub named: String,
    /// The uncompressed point, as the curve carries it.
    point: Vec<u8>,
}

/// Who a plugin's images are named as signed by: a key or a keyless identity.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum Signer {
    /// A P-256 public key, as SPKI PEM, checked by its signature alone.
    Pem {
        /// The key, PEM-armoured.
        pem: String,
    },
    /// A Sigstore keyless identity: the OIDC issuer, the certificate subject it issued
    /// to, and the source repository the certificate names the build as running in.
    Identity {
        /// The OIDC issuer.
        issuer: String,
        /// The subject the certificate names.
        subject: String,
        /// The source repository the certificate names, as it writes it.
        repository: String,
    },
}

impl Signer {
    /// The key this names, read: nothing where it names a keyless identity, and
    /// [`Unusable`] where its PEM is not a P-256 public key.
    #[must_use]
    pub fn key(&self, named: &str) -> Option<Result<Key, Unusable>> {
        match self {
            Self::Pem { pem } => Some(Key::from_pem(named, pem)),
            Self::Identity { .. } => None,
        }
    }

    /// The keyless identity this names, called `named`: nothing where it names a key.
    #[must_use]
    pub fn identity(&self, named: &str) -> Option<Identity> {
        match self {
            Self::Pem { .. } => None,
            Self::Identity {
                issuer,
                subject,
                repository,
            } => Some(Identity {
                named: named.to_owned(),
                issuer: issuer.clone(),
                subject: subject.clone(),
                repository: repository.clone(),
            }),
        }
    }
}

/// Who the image one service of a plugin runs is named as signed by, as a catalogue entry
/// or a bundle pin carries it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Keyed {
    /// The id of the service whose image it signs.
    pub service: String,
    /// Who signs it.
    #[serde(flatten)]
    pub signer: Signer,
}

/// The keys and keyless identities one image is checked against.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named {
    /// The keys, read.
    pub keys: Vec<Key>,
    /// The keyless identities.
    pub identities: Vec<Identity>,
}

/// A key that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{named} is not a PEM public key on the P-256 curve: {why}")]
pub struct Unusable {
    /// What the operator called it.
    pub named: String,
    /// What is wrong with it.
    pub why: String,
}

impl Key {
    /// One key, read from the PEM an operator holds.
    ///
    /// P-256 and nothing else, because that is the curve the signatures in question
    /// are made on, and a key on another curve would verify nothing while looking
    /// like it might. The wrapper around the point is fixed for this curve, so it is
    /// checked as a prefix — a key that is not this shape is told so, rather than
    /// having its last sixty-five bytes read as a point.
    ///
    /// # Errors
    ///
    /// Returns [`Unusable`] where the text is not a PEM block, is not base64, or
    /// does not carry a P-256 point.
    pub fn from_pem(named: &str, pem: &str) -> Result<Self, Unusable> {
        let refuse = |why: &str| Unusable {
            named: named.to_owned(),
            why: why.to_owned(),
        };
        if !pem.lines().any(|line| line.starts_with("-----BEGIN ")) {
            return Err(refuse("it is not a PEM block"));
        }
        let body: String = pem
            .lines()
            .filter(|line| !line.starts_with("-----"))
            .flat_map(str::chars)
            .filter(|letter| !letter.is_whitespace())
            .collect();
        if body.is_empty() {
            return Err(refuse("it carries no base64 between its markers"));
        }
        let mut der = decoded(&body).ok_or_else(|| refuse("its base64 does not decode"))?;
        if !der.starts_with(P256_SPKI_PREFIX) || der.len() != P256_SPKI_PREFIX.len() + P256_POINT {
            return Err(refuse(
                "its wrapper is not the one a P-256 public key carries",
            ));
        }
        Ok(Self {
            named: named.to_owned(),
            point: der.split_off(P256_SPKI_PREFIX.len()),
        })
    }

    /// Whether this key made this signature over these bytes.
    pub(crate) fn made(&self, signature: &[u8], over: &[u8]) -> bool {
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, &self.point)
            .verify(over, signature)
            .is_ok()
    }

    /// The SHA-256 of the key as its PEM carries it, in lower-case hexadecimal.
    ///
    /// What tells one key from another where both go by the same name: a key that is
    /// replaced keeps what it is called and changes this.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        let mut der = P256_SPKI_PREFIX.to_vec();
        der.extend_from_slice(&self.point);
        crate::secret::render(ring::digest::digest(&ring::digest::SHA256, &der).as_ref())
    }
}

/// Base64, as the wrappers around keys and signatures carry it.
pub(crate) fn decoded(text: &str) -> Option<Vec<u8>> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.decode(text).ok()
}

/// What this build makes of what a registry answered about one image.
///
/// `answer` is the registry's, already given. `keys` is what the operator holds, and
/// an empty set is not an error: it is the honest reason a signature that is offered
/// cannot be checked, and it produces *unproven* rather than either of the other two.
#[must_use]
pub fn held(
    image: &Image,
    answer: &Result<Vec<Offered>, Unanswerable>,
    keys: &[Key],
) -> Provenance {
    let offered = match answer {
        Err(unanswerable) => return unanswered(unanswerable),
        Ok(offered) => offered,
    };

    if offered.is_empty() {
        return Provenance::Unproven {
            why: format!(
                "{} offers no signature for {}; its publisher has made no claim about \
                 it, which is not the same as one that did not hold",
                image.repository, image.digest
            ),
        };
    }

    if keys.is_empty() {
        return Provenance::Unproven {
            why: format!(
                "{} offers {} signature(s) for {} and this build holds no key to check \
                 one against, so nothing has been established",
                image.repository,
                offered.len(),
                image.digest
            ),
        };
    }

    let mut faults: Vec<String> = Vec::new();
    for (at, one) in offered.iter().enumerate() {
        if let Err(why) = about(&one.payload, &image.digest) {
            faults.push(format!("signature {at}: {why}"));
            continue;
        }
        if let Some(key) = keys
            .iter()
            .find(|key| key.made(&one.signature, one.payload.as_bytes()))
        {
            return Provenance::Signed {
                by: key.named.clone(),
            };
        }
        faults.push(format!(
            "signature {at}: no key this build holds made it — the keys tried were {}",
            keys.iter()
                .map(|key| key.named.as_str())
                .collect::<Vec<&str>>()
                .join(", ")
        ));
    }

    Provenance::Refused {
        why: format!(
            "{} claims a signature for {} that does not hold: {}",
            image.repository,
            image.digest,
            faults.join("; ")
        ),
    }
}

/// What nothing follows from: a question about an image nobody could put.
fn unanswered(unanswerable: &Unanswerable) -> Provenance {
    Provenance::Unproven {
        why: format!(
            "{unanswerable}; nothing about this image follows from a question nobody could put"
        ),
    }
}

/// What two reads of one image come to together: signed where either is, else refused
/// where either is, else unproven for both their reasons.
fn either(one: Provenance, other: Provenance) -> Provenance {
    match (one, other) {
        (one @ Provenance::Signed { .. }, _) | (_, one @ Provenance::Signed { .. }) => one,
        (
            Provenance::Refused { why },
            Provenance::Refused { why: also } | Provenance::Unproven { why: also },
        ) => Provenance::Refused {
            why: format!("{why}; and {also}"),
        },
        (Provenance::Unproven { why }, Provenance::Refused { why: also }) => Provenance::Refused {
            why: format!("{also}; and {why}"),
        },
        (Provenance::Unproven { why }, Provenance::Unproven { why: also }) => {
            Provenance::Unproven {
                why: format!("{why}; and {also}"),
            }
        }
    }
}

/// What each image `manifest` pins is vouched for by those `named` for the service that
/// runs it, none for a service nobody is named for: its signatures asked of the registry,
/// and its Sigstore attestations where an identity is named.
pub async fn signed_by(
    manifest: &lemonfiber_plugin::Manifest,
    named: &std::collections::BTreeMap<String, Named>,
    asking: &dyn lemonfiber_ports::registry::Registry,
) -> Vec<Vouch> {
    let nobody = Named::default();
    let mut images = Vec::new();
    for service in &manifest.services {
        let named = named.get(&service.id).unwrap_or(&nobody);
        images.push(vouch(service, named, asking).await);
    }
    images
}

/// What one service's image is vouched for by those `named` for it.
async fn vouch(
    service: &lemonfiber_plugin::Service,
    named: &Named,
    asking: &dyn lemonfiber_ports::registry::Registry,
) -> Vouch {
    let image = Image::new(&service.image, &service.digest);
    let signatures = asking.signatures(&image).await;
    let signed = held(&image, &signatures, &named.keys);
    let held = if named.identities.is_empty() {
        signed
    } else {
        let certified = certified_by(&image, &signatures, &named.identities);
        let attested = attested_by(
            &image,
            &asking.attestations(&image).await,
            &named.identities,
        );
        either(either(signed, certified), attested)
    };
    Vouch {
        service: service.id.clone(),
        image: service.image.clone(),
        digest: service.digest.clone(),
        held,
        built_on: None,
    }
}

/// Whether a signing payload is about this exact image.
///
/// The first thing asked of a signature and the one that needs no key: a payload
/// naming another image is a signature somebody really made, about something else,
/// and taking it as this image's would let any signed image vouch for any other.
fn about(payload: &str, digest: &str) -> Result<(), String> {
    let read: serde_json::Value = serde_json::from_str(payload)
        .map_err(|why| format!("its payload is not readable as a signing document ({why})"))?;
    let named = read
        .get("critical")
        .and_then(|critical| critical.get("image"))
        .and_then(|image| image.get("docker-manifest-digest"))
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "its payload names no image digest".to_owned())?;
    if named != digest {
        return Err(format!(
            "its payload is about {named} rather than about {digest}"
        ));
    }
    Ok(())
}

/// What one of a plugin's images is vouched for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Vouch {
    /// The service the image runs as.
    pub service: String,
    /// The registry path, as the manifest declares it.
    pub image: String,
    /// The digest that fixes what runs.
    pub digest: String,
    /// What this build makes of it.
    #[serde(flatten)]
    pub held: Provenance,
    /// What the service says its image is built on, and what its build provenance makes
    /// of that, where it says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub built_on: Option<Based>,
}

/// Every image a plugin pins, and what anybody has said about each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Vouched {
    /// The plugin's id.
    pub id: String,
    /// One answer per image it pins.
    pub images: Vec<Vouch>,
    /// Whether what was found stops an install.
    ///
    /// An unproven image does not: a publisher who signed nothing has made no claim,
    /// and refusing every unsigned image would refuse most of the registry. A refused
    /// one does, because a claim that did not hold is worse than none, and so does an
    /// upstream image a service says it is built on that its build provenance does not
    /// record.
    pub installable: bool,
}

/// What a plugin's images are vouched for, asked of a registry.
///
/// # Errors
///
/// [`Unasked`] where the source holds no manifest this build can read. Everything a
/// registry does or does not say is an answer inside [`Vouched`], never an error:
/// *nothing could be established* is a verdict this read exists to give.
pub async fn vouched(
    manifest: &lemonfiber_plugin::Manifest,
    keys: &[Key],
    asking: &dyn lemonfiber_ports::registry::Registry,
) -> Vouched {
    let named = Named {
        keys: keys.to_vec(),
        identities: Vec::new(),
    };
    let mut images = Vec::new();
    for service in &manifest.services {
        let mut one = vouch(service, &named, asking).await;
        if let Some(built_on) = &service.built_on {
            let image = Image::new(&service.image, &service.digest);
            one.built_on = Some(based(&service.id, built_on, &asking.built(&image).await));
        }
        images.push(one);
    }
    // A plugin pinning no image is one this read has established nothing about, and
    // saying it may be installed would be answering a question nobody asked. The
    // format refuses a manifest with no service; a read that quietly passed one
    // would be the second opinion that disagrees.
    let installable = !images.is_empty()
        && !images.iter().any(|one| {
            one.held.refuses()
                || one
                    .built_on
                    .as_ref()
                    .is_some_and(|built_on| built_on.held.refuses())
        });
    Vouched {
        id: manifest.plugin.id.clone(),
        images,
        installable,
    }
}

#[cfg(test)]
mod tests;
