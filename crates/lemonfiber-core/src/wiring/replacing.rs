//! The parts a choice of filler takes out of their form.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_manifest::Manifest;

use super::{filled, settle, Chosen, Reaches, Settled, Whose};
use crate::plugin::Installed;

/// Every service the operator's choices in `chosen` take out of its form: each one a
/// choice or a decline passed over that fills nothing anything asks for, with the
/// upstream each such adapter fronts, in the order the stack and its plugins declare them.
/// A media server a choice passed over is one only where the chosen one stands in for it.
#[must_use]
pub fn replaced(manifest: &Manifest, installed: &[Installed], chosen: &Chosen) -> Vec<String> {
    let wired = settle(manifest, installed, chosen);
    let filling: BTreeSet<String> = filled(&wired, installed).into_values().flatten().collect();
    let passed_over: BTreeSet<&String> = wired
        .iter()
        .filter_map(|one| match &one.reaches {
            Reaches::Asked {
                capability,
                services,
                settled:
                    Settled::Chosen {
                        whose: Whose::Operator,
                        over,
                        ..
                    },
                ..
            } => Some((
                over,
                services.first().filter(|_| capability == serve::CAPABILITY),
            )),
            Reaches::Asked {
                settled: Settled::Declined { over },
                ..
            } => Some((over, None)),
            _ => None,
        })
        .flat_map(|(over, serving)| {
            over.iter().filter(move |other| {
                serving.is_none_or(|chosen| {
                    super::serving::stood_in(manifest, installed, chosen, other)
                })
            })
        })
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
