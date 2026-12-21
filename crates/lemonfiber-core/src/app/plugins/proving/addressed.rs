//! What an action on a plugin's containers addresses.

use std::collections::BTreeSet;

use crate::app::Ctx;
use crate::plugin::Installed;

/// What an action on a plugin's containers addresses: its own services and the egress
/// written beside each declaring one, under its own profile and those of the services
/// they run inside.
pub(in crate::app::plugins) struct Addressed {
    /// Its services, then the egress written beside each declaring one.
    pub(super) services: Vec<String>,
    /// Its own profile and those of the services its services run inside.
    pub(super) profiles: BTreeSet<String>,
}

impl Addressed {
    /// What an action on `installed`'s containers addresses on this machine.
    pub(in crate::app::plugins) fn of(ctx: &Ctx, installed: &Installed) -> Self {
        let alongside = crate::app::project::alongside(ctx, installed);
        Self {
            services: installed
                .services
                .iter()
                .map(|placed| placed.service.clone())
                .chain(alongside.egresses)
                .collect(),
            profiles: std::iter::once(crate::plugin::profile_of(installed))
                .chain(alongside.profiles)
                .collect(),
        }
    }

    /// What it addresses but each of `held` and the egress written beside each of them.
    pub(super) fn but(&self, held: &[String]) -> Vec<String> {
        let left_out: BTreeSet<String> = held
            .iter()
            .cloned()
            .chain(held.iter().map(|service| crate::egress::of(service)))
            .collect();
        self.services
            .iter()
            .filter(|service| !left_out.contains(*service))
            .cloned()
            .collect()
    }
}
