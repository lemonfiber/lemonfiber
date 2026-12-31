//! Whose choice settles what several services here can do: the operator's, and the stack's
//! where they made none that still stands.

use std::collections::BTreeMap;

use lemonfiber_manifest::{Manifest, Wiring};

use super::settling::claimants;
use super::{Chosen, Whose};
use crate::plugin::first_party::FirstParty;
use crate::plugin::Installed;

/// The claimant among `names` a choice settles on, with whose choice it is: the operator's,
/// `operators`, where it names one of them, and the stack's, `stacks`, otherwise. A choice
/// naming a service that claims nothing here is none.
pub(super) fn settled_on(
    (installed, trusted): (&[Installed], &[FirstParty]),
    names: &[String],
    operators: Option<&str>,
    stacks: Option<&str>,
) -> Option<(String, Whose)> {
    [(operators, Whose::Operator), (stacks, Whose::Stack)]
        .into_iter()
        .find_map(|(chose, whose)| Some((answering(installed, trusted, names, chose?)?, whose)))
}

/// The claimant of `capability` among `names` the operator's choice settles on, or the
/// stack's where the operator's names none of them.
pub(crate) fn choice(
    manifest: &Manifest,
    (installed, trusted): (&[Installed], &[FirstParty]),
    chosen: &Chosen,
    capability: &str,
    names: &[String],
) -> Option<String> {
    settled_on(
        (installed, trusted),
        names,
        chosen.filler(capability),
        stacks(manifest, capability).and_then(|wiring| wiring.filled_by.as_deref()),
    )
    .map(|(service, _)| service)
}

/// The service each choice settles its capability on, the operator's or the stack's, by the
/// capability: nothing for one naming no service that claims it here.
pub(super) fn choices(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
    trusted: &[FirstParty],
) -> BTreeMap<String, String> {
    let stacks = manifest
        .wirings
        .iter()
        .filter(|wiring| wiring.filled_by.is_some())
        .filter_map(|wiring| wiring.asks.as_deref());
    chosen
        .choices()
        .map(|(capability, _)| capability)
        .chain(stacks)
        .filter_map(|capability| {
            let names: Vec<String> = claimants(manifest, installed, (capability, &[]), trusted)
                .into_iter()
                .map(|one| one.service)
                .collect();
            choice(manifest, (installed, trusted), chosen, capability, &names)
                .map(|service| (capability.to_owned(), service))
        })
        .collect()
}

/// Whether the operator gave `capability` to another service than `service`, one that
/// claims it here.
pub(crate) fn given_from(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
    (capability, service): (&str, &str),
) -> bool {
    let trusted = crate::plugin::first_party::TRUSTED;
    chosen.filler(capability).is_some_and(|filler| {
        filler != service
            && claimants(manifest, installed, (capability, &[]), trusted)
                .iter()
                .any(|one| one.service == filler)
    })
}

/// The link of the stack's that chooses what fills `capability`, where it chose.
pub(super) fn stacks<'a>(manifest: &'a Manifest, capability: &str) -> Option<&'a Wiring> {
    manifest
        .wirings
        .iter()
        .find(|wiring| wiring.asks.as_deref() == Some(capability) && wiring.filled_by.is_some())
}

/// The claimant among `names` answering for the service `chose` names: that service where
/// it claims, and otherwise the adapter in front of it that the first-party plugin moved
/// in its place brings, which stands where it stood. Another plugin's service fronting
/// it is never credited with the choice.
pub(super) fn answering(
    installed: &[Installed],
    trusted: &[FirstParty],
    names: &[String],
    chose: &str,
) -> Option<String> {
    if names.iter().any(|one| one == chose) {
        return Some(chose.to_owned());
    }
    crate::project::moving(installed, chose, trusted)?
        .services
        .iter()
        .filter(|placed| placed.fronts.as_deref() == Some(chose))
        .map(|placed| placed.service.clone())
        .find(|adapter| names.contains(adapter))
}
