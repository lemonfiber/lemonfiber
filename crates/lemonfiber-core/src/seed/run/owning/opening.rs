//! The parts the household reaches that stay closed to it until lemonfiber holds them.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_contract::capabilities::request::intake;
use lemonfiber_manifest::{Bind, Service};

use super::{kept_off, ours, Ctx};
use crate::baseline::Baseline;
use crate::plugin::{Installed, Reached};
use crate::wiring::Fillers;

/// The contracts whose speaker stands in front of a part that belongs to whoever comes to
/// it first.
const FIRST_COME: [(&str, u32); 2] = [
    (claim::CAPABILITY, claim::MAJOR),
    (intake::CAPABILITY, intake::MAJOR),
];

/// Each service of `services` and `installed` closed to the household: each it reaches that
/// belongs to whoever comes to it first, among `fillers`, and that `baseline` does not
/// record lemonfiber holding, and each [`kept_off`] it.
pub(crate) fn unopened(
    fillers: &Fillers,
    (services, installed): (&[Service], &[Installed]),
    baseline: &Baseline,
) -> BTreeSet<String> {
    let reached = household(services, installed);
    fillers
        .services()
        .filter(|speaker| {
            FIRST_COME
                .iter()
                .any(|(capability, major)| speaker.contracted(capability, *major))
        })
        .map(|speaker| (fillers.fronted_by(speaker).unwrap_or(speaker), speaker))
        .filter(|(part, _)| reached.contains(part.id.as_str()))
        .filter(|(part, speaker)| !ours(baseline, &part.id, speaker.installed_at))
        .map(|(part, _)| part.id.clone())
        .chain(kept_off(fillers, installed, baseline))
        .collect()
}

/// [`unopened`] for `services` as the baseline stands.
pub(crate) fn unopened_here(
    ctx: &Ctx,
    fillers: &Fillers,
    services: (&[Service], &[Installed]),
) -> BTreeSet<String> {
    let (baseline, _) = super::super::load_baseline(ctx).starting();
    unopened(fillers, services, &baseline)
}

/// Each service the household reaches, by a port of its own or by a name.
fn household<'a>(services: &'a [Service], installed: &'a [Installed]) -> BTreeSet<&'a str> {
    services
        .iter()
        .filter(|service| service.bind == Some(Bind::Lan))
        .filter(|service| !crate::project::moved_in_place(installed, &service.id))
        .map(|service| service.id.as_str())
        .chain(
            installed
                .iter()
                .flat_map(|plugin| &plugin.services)
                .filter(|placed| {
                    placed
                        .reached
                        .as_ref()
                        .and_then(Reached::hostname)
                        .is_some()
                })
                .map(|placed| placed.service.as_str()),
        )
        .collect()
}
