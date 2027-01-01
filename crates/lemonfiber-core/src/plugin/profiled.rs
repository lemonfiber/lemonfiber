//! The services of a first-party plugin, in the stack profile its bundle entry places them
//! in, whatever its stage.
//!
//! A plugin the bundle assembles or installs takes the place of one of the stack's parts,
//! and one it offers stands in for one, so its services start and stop with the forms
//! whose closure holds that profile, are narrowed away with that profile's protocol, and
//! are surveyed and waited on beside the stack's own services. Any other plugin's services
//! sit in a profile of the plugin's own, which joins the closure of each form its manifest
//! names.

use std::collections::BTreeSet;

use lemonfiber_bundled::{PINNED, Pinned};
use lemonfiber_manifest::Criticality;

use super::Installed;

/// One service of a plugin the bundle installs or offers, as a service of the stack
/// profile it sits in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profiled {
    /// Its id, which is its Compose service name.
    pub id: String,
    /// What it is called in front of an operator.
    pub name: String,
    /// What it does for the operator, in its plugin's words.
    pub describes: String,
    /// The stack profile it sits in.
    pub profile: String,
    /// How much its absence costs, as its plugin declares it.
    pub criticality: Criticality,
}

/// What a survey of the stack reads beside its manifest: the services plugins run in its
/// profiles, and which services a form is up without.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Beside {
    /// Each service of a plugin that sits in one of the stack's profiles.
    pub services: Vec<Profiled>,
    /// Every service the operator's choice of another filler takes out of its form, by id.
    pub replaced: BTreeSet<String>,
    /// Every service held back until the operator gives what it waits for, by id.
    pub waiting: BTreeSet<String>,
}

impl Beside {
    /// Whether a form is up whatever the service `id` does: one another stands in for, or
    /// one that waits.
    #[must_use]
    pub fn aside(&self, id: &str) -> bool {
        self.replaced.contains(id) || self.waiting.contains(id)
    }
}

/// The bundle's pin of `installed` and the stack profile it names, where the bundle places
/// it in one: a first-party plugin, or a part running in the place of the stack's service
/// from another copy than the one pinned.
fn pinned(installed: &Installed) -> Option<(&'static Pinned, &'static str)> {
    pinned_in(PINNED, installed)
}

/// The pin of `installed` among `pins` and the stack profile it names, whatever its stage.
fn pinned_in<'p>(pins: &'p [Pinned], installed: &Installed) -> Option<(&'p Pinned, &'p str)> {
    pins.iter()
        .filter(|pin| {
            let set = std::slice::from_ref(&pin.first_party);
            super::first_party::holds(set, installed)
                || super::first_party::stands_for(set, installed, pin.first_party.plugin)
        })
        .find_map(|pin| pin.profile.map(|profile| (pin, profile)))
}

/// The Compose profile `installed`'s services sit in: the stack profile its bundle entry
/// names where it is a first-party plugin, and the plugin's own otherwise.
#[must_use]
pub fn profile_of(installed: &Installed) -> String {
    pinned(installed).map_or_else(
        || super::profile(&installed.plugin),
        |(_, profile)| profile.to_owned(),
    )
}

/// Every service of `installed` kept running in a stack profile, in the order each plugin
/// declares them.
#[must_use]
pub fn profiled(installed: &[Installed]) -> Vec<Profiled> {
    let mut found = Vec::new();
    for one in installed {
        let Some((pin, profile)) = pinned(one) else {
            continue;
        };
        let declared = lemonfiber_plugin::Manifest::from_toml(pin.copy)
            .map(|manifest| manifest.services)
            .unwrap_or_default();
        for placed in one
            .services
            .iter()
            .filter(|placed| placed.fields.schedule.is_none())
        {
            found.push(Profiled {
                id: placed.service.clone(),
                name: placed.called().to_owned(),
                describes: placed.description.clone(),
                profile: profile.to_owned(),
                criticality: declared
                    .iter()
                    .find(|service| service.id == placed.service)
                    .map_or(Criticality::Optional, |service| {
                        criticality(service.criticality)
                    }),
            });
        }
    }
    found
}

/// Every service of `installed` kept running, those of a plugin the bundle does not pin in
/// the profile of its own among them, whose absence its record gives no weight.
#[must_use]
pub fn every(installed: &[Installed]) -> Vec<Profiled> {
    let mut found = profiled(installed);
    for one in installed.iter().filter(|one| pinned(one).is_none()) {
        found.extend(
            one.services
                .iter()
                .filter(|placed| placed.fields.schedule.is_none())
                .map(|placed| Profiled {
                    id: placed.service.clone(),
                    name: placed.called().to_owned(),
                    describes: placed.description.clone(),
                    profile: super::profile(&one.plugin),
                    criticality: Criticality::Optional,
                }),
        );
    }
    found
}

/// Every plugin of `installed` whose services sit in a profile of its own, with the forms
/// that profile joins.
#[must_use]
pub fn joining(installed: &[Installed]) -> Vec<crate::stack::closure::Joining> {
    installed
        .iter()
        .filter(|one| pinned(one).is_none())
        .map(|one| crate::stack::closure::Joining {
            plugin: one.plugin.clone(),
            profile: super::profile(&one.plugin),
            services: one
                .services
                .iter()
                .map(|placed| placed.service.clone())
                .collect(),
            forms: one.forms.clone(),
        })
        .collect()
}

/// A plugin's criticality as the stack's vocabulary names the same weight.
const fn criticality(declared: lemonfiber_plugin::Criticality) -> Criticality {
    match declared {
        lemonfiber_plugin::Criticality::Critical => Criticality::Critical,
        lemonfiber_plugin::Criticality::Core => Criticality::Core,
        lemonfiber_plugin::Criticality::Important => Criticality::Important,
        lemonfiber_plugin::Criticality::Enhancing => Criticality::Enhancing,
        lemonfiber_plugin::Criticality::Optional => Criticality::Optional,
    }
}

#[cfg(test)]
mod tests;
