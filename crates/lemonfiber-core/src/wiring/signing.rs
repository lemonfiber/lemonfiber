//! What a choice of media server does about signing in: `identity.source` goes along with
//! `media.serve` where one server does both, and a household left watching through one
//! server and signing in through another is told so.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::{identity::source, media::serve};
use lemonfiber_manifest::Manifest;
use serde::Serialize;

use super::serving::behind;
use super::settling::claimants;
use super::substituting::{asks_for, name};
use super::{filled, Chosen, Wired};
use crate::plugin::first_party::TRUSTED;
use crate::plugin::Installed;

/// A capability the service chosen fills as well, in the same act.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Along {
    /// The capability that goes along with the one chosen for.
    pub capability: String,
    /// What fills it now, where one service does.
    pub was: Option<String>,
    /// What people call the service that fills it from then on.
    pub called: String,
}

/// The two media servers of a household that watches through one and signs in through the
/// other, by what people call them, each with its service beside it where both are called
/// the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SignedInApart {
    /// The one it watches through.
    pub watched: String,
    /// The one it signs in through.
    pub signed_in: String,
}

/// Every service filling each capability asked for.
type Filled = BTreeMap<String, Vec<String>>;

/// The one service `held` says fills `capability`, where one does.
pub(super) fn only<'a>(held: &'a Filled, capability: &str) -> Option<&'a str> {
    match held.get(capability)?.as_slice() {
        [one] => Some(one),
        _ => None,
    }
}

/// Signing in, where choosing `service` for `capability` over `was` takes it along: where
/// `service` provides it too and, as `before` stands, `was` fills it or nobody was settled on.
pub(super) fn along(
    (manifest, installed): (&Manifest, &[Installed]),
    before: &[Wired],
    (capability, service, was): (&str, &str, Option<&str>),
) -> Vec<Along> {
    let asked = before.iter().any(|one| asks_for(one, source::CAPABILITY));
    let provides = claimants(manifest, installed, (source::CAPABILITY, &[]), TRUSTED)
        .iter()
        .any(|one| one.service == service);
    if capability != serve::CAPABILITY || !asked || !provides {
        return Vec::new();
    }
    let held = filled(before, installed);
    let elsewhere = held
        .get(source::CAPABILITY)
        .into_iter()
        .flatten()
        .any(|one| Some(one.as_str()) != was);
    if elsewhere {
        return Vec::new();
    }
    vec![Along {
        capability: source::CAPABILITY.to_owned(),
        was: only(&held, source::CAPABILITY).map(str::to_owned),
        called: name(manifest, installed, service),
    }]
}

/// The choices `chosen` become with `service` chosen for `capability` and for each of `along`.
pub(super) fn choosing(
    chosen: &Chosen,
    (capability, service): (&str, &str),
    along: &[Along],
) -> Chosen {
    std::iter::once(capability)
        .chain(along.iter().map(|one| one.capability.as_str()))
        .fold(chosen.clone(), |held, one| {
            held.recorded(&held.with(one, service))
        })
}

/// The two media servers a choice for `capability` leaves the household with, as `after`
/// stands: nothing where one does both, where either is settled on nobody, or where the
/// choice is of something else.
pub(super) fn apart(
    (manifest, installed): (&Manifest, &[Installed]),
    after: &[Wired],
    capability: &str,
) -> Option<SignedInApart> {
    if ![serve::CAPABILITY, source::CAPABILITY].contains(&capability) {
        return None;
    }
    let held = filled(after, installed);
    let (watching, signing) = (
        only(&held, serve::CAPABILITY)?,
        only(&held, source::CAPABILITY)?,
    );
    let server = |one| behind(installed, one).map_or(one, |placed| placed.service.as_str());
    if server(watching) == server(signing) {
        return None;
    }
    let [watched, signed_in] = [watching, signing].map(|one| name(manifest, installed, one));
    if watched == signed_in {
        return Some(SignedInApart {
            watched: format!("{watched} ({watching})"),
            signed_in: format!("{signed_in} ({signing})"),
        });
    }
    Some(SignedInApart { watched, signed_in })
}
