//! What installing a plugin would change in the wiring, stated before it happens.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::network::egress;
use lemonfiber_contract::capabilities::stream::guard;
use lemonfiber_manifest::Manifest;
use serde::Serialize;

use super::signing::only;
use super::substituting::name;
use super::{filled, settle, substitute, Chosen, Contest, Reaches, Settled, Wired};
use crate::origin::Origin;
use crate::plugin::Installed;

/// A service that can be chosen to fill a capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "WiringCandidate")]
pub struct Candidate {
    /// The service, as a choice of it names it.
    pub service: String,
    /// What people call it.
    pub called: String,
}

/// A capability a plugin's service provides and another service goes on filling until the
/// operator chooses the plugin's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct StandingBy {
    /// The capability.
    pub capability: String,
    /// The plugin's service, which does nothing for it until it is chosen.
    pub candidate: Candidate,
    /// The service that goes on filling it.
    pub filler: Candidate,
    /// Whether the one that fills it runs now; absent where the engine could not say, and where
    /// it runs only at the times it names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<bool>,
}

/// `service` as a candidate, by what people call it.
fn candidate(manifest: &Manifest, installed: &[Installed], service: &str) -> Candidate {
    Candidate {
        service: service.to_owned(),
        called: name(manifest, installed, service),
    }
}

/// Every ask `adding`'s services would make once it is installed beside `installed`, as
/// each would then stand.
#[must_use]
pub fn asked_by(
    manifest: &Manifest,
    installed: &[Installed],
    adding: &Installed,
    chosen: &Chosen,
) -> Vec<Wired> {
    let mut after = installed.to_vec();
    after.push(adding.clone());
    settle(manifest, &after, chosen)
        .into_iter()
        .filter(
            |wired| matches!(&wired.origin, Origin::Plugin { named } if *named == adding.plugin),
        )
        .collect()
}

/// Every ask that installing `adding` would leave contested and that is not contested
/// now, answered as it would then stand.
///
/// The change an install makes to the wiring, which is a change like any other and is
/// stated before it happens: an ask one service answered becomes an ask nothing answers
/// until somebody chooses, and an operator finding that out from a service that stopped
/// reaching its library would have been told nothing by a rehearsal that said
/// everything else.
///
/// `standing` is every plugin as it stands now and `beside` those `adding` joins: an update
/// joins all but the version it replaces.
#[must_use]
pub fn contested_by(
    manifest: &Manifest,
    (standing, beside): (&[Installed], &[Installed]),
    adding: &Installed,
    chosen: &Chosen,
) -> Vec<Contest> {
    let already = contests(&settle(manifest, beside, chosen), (manifest, beside));
    let before = filled(&settle(manifest, standing, chosen), standing);
    let mut after = beside.to_vec();
    after.push(adding.clone());
    contests(&settle(manifest, &after, chosen), (manifest, &after))
        .into_iter()
        .filter(|one| {
            !already
                .iter()
                .any(|was| was.by == one.by && was.capability == one.capability)
        })
        .map(|one| {
            let now = only(&before, &one.capability).map(|now| candidate(manifest, standing, now));
            Contest {
                goes_on: now.is_some() && one.capability == guard::CAPABILITY,
                now,
                ..one
            }
        })
        .collect()
}

/// Every capability a service of `adding` provides that something asks one filler of and
/// another service goes on filling, by the operator's choice or the stack's, once it is
/// installed beside `installed`: each the plugin's service could be chosen for.
#[must_use]
pub fn standing_by(
    manifest: &Manifest,
    installed: &[Installed],
    adding: &Installed,
    chosen: &Chosen,
) -> Vec<StandingBy> {
    let mut after = installed.to_vec();
    after.push(adding.clone());
    let wired = settle(manifest, &after, chosen);
    let held = filled(&wired, &after);
    let passed_over: BTreeSet<(&str, &str)> = wired
        .iter()
        .filter_map(|one| match &one.reaches {
            Reaches::Asked {
                capability,
                settled: Settled::Chosen { over, .. },
                ..
            } => Some((capability, over)),
            _ => None,
        })
        .flat_map(|(capability, over)| over.iter().map(|one| (capability.as_str(), one.as_str())))
        .filter(|(_, service)| adding.services.iter().any(|one| one.service == *service))
        .collect();
    passed_over
        .into_iter()
        .filter(|(capability, service)| {
            substitute(manifest, &after, chosen, capability, service).is_ok()
        })
        .filter_map(|(capability, service)| {
            Some(StandingBy {
                capability: capability.to_owned(),
                candidate: candidate(manifest, &after, service),
                filler: candidate(manifest, &after, only(&held, capability)?),
                running: None,
            })
        })
        .collect()
}

/// Every link that stands contested among `installed`, as the contest it is.
fn contests(wired: &[Wired], (manifest, installed): (&Manifest, &[Installed])) -> Vec<Contest> {
    wired
        .iter()
        .filter_map(|one| match &one.reaches {
            Reaches::Asked {
                capability,
                settled: Settled::Contested { claimants },
                origins,
                ..
            } => Some(Contest {
                by: one.by.clone(),
                capability: capability.clone(),
                claimants: claimants.clone(),
                now: None,
                goes_on: false,
                stops: capability == egress::CAPABILITY && one.by != crate::PRODUCT,
                candidates: origins
                    .keys()
                    .map(|one| candidate(manifest, installed, one))
                    .collect(),
            }),
            _ => None,
        })
        .collect()
}
