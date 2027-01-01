//! The parts a choice of filler takes out of their form.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::{identity::source, media::serve};
use lemonfiber_manifest::Manifest;

use super::settling::claimants;
use super::signing::only;
use super::{Chosen, Reaches, Settled, Whose, filled, settle};
use crate::plugin::Installed;
use crate::plugin::first_party::TRUSTED;

/// Every service the operator's choices in `chosen` take out of its form: each one a
/// choice or a decline passed over that fills nothing anything asks for, with the
/// upstream each such adapter fronts, in the order the stack and its plugins declare them.
/// A media server passed over, for what is watched or for signing in, is one only where the
/// one filling `media.serve` stands in for it.
#[must_use]
pub fn replaced(manifest: &Manifest, installed: &[Installed], chosen: &Chosen) -> Vec<String> {
    let wired = settle(manifest, installed, chosen);
    let held = filled(&wired, installed);
    let serving = only(&held, serve::CAPABILITY);
    let servers = claimants(manifest, installed, (serve::CAPABILITY, &[]), TRUSTED);
    let goes = |capability: &str, other: &str| {
        ![serve::CAPABILITY, source::CAPABILITY].contains(&capability)
            || !servers.iter().any(|one| one.service == other)
            || serving
                .is_some_and(|chosen| super::serving::stood_in(manifest, installed, chosen, other))
    };
    let filling: BTreeSet<&String> = held.values().flatten().collect();
    let passed_over: BTreeSet<&String> = wired
        .iter()
        .filter_map(|one| match &one.reaches {
            Reaches::Asked {
                capability,
                settled:
                    Settled::Chosen {
                        whose: Whose::Operator,
                        over,
                        ..
                    },
                ..
            } => Some((over, Some(capability))),
            Reaches::Asked {
                settled: Settled::Declined { over },
                ..
            } => Some((over, None)),
            _ => None,
        })
        .flat_map(|(over, chosen_for)| over.iter().map(move |other| (other, chosen_for)))
        .filter(|(other, chosen_for)| chosen_for.is_none_or(|capability| goes(capability, other)))
        .map(|(other, _)| other)
        .filter(|service| !filling.contains(*service))
        .collect();
    let fronted: BTreeSet<&String> = installed
        .iter()
        .flat_map(|one| {
            one.services
                .iter()
                .filter(|placed| passed_over.contains(&placed.service))
                .filter_map(|placed| one.upstream_of(placed))
                .map(|upstream| &upstream.service)
        })
        .filter(|upstream| !filling.contains(*upstream))
        .collect();
    let mut listed = BTreeSet::new();
    manifest
        .services
        .iter()
        .map(|service| &service.id)
        .chain(
            installed
                .iter()
                .flat_map(|one| one.services.iter().map(|placed| &placed.service)),
        )
        .filter(|id| passed_over.contains(id) || fronted.contains(id))
        .filter(|id| listed.insert(*id))
        .cloned()
        .collect()
}
