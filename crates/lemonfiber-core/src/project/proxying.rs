//! What the stack's proxy publishes on the host: the port of each service it alone
//! fronts, which publishes nothing itself, and its own ports only where a domain a
//! network resolves is recorded, since without one nothing is promised to reach a name it
//! answers.

use std::collections::BTreeSet;

use lemonfiber_manifest::Manifest;

use super::entry::{Tier, Unit};
use crate::plugin::Installed;
use crate::wiring::Chosen;

/// What the project publishes for the stack's proxy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Proxying {
    /// The service the filler of `proxy.front` fronts, or the filler where it fronts none.
    proxy: String,
    /// The port of each service it publishes in that service's place.
    lan: Vec<u16>,
    /// Whether it publishes its own ports.
    named: bool,
}

impl Proxying {
    /// What the project publishes for the proxy among `manifest`'s services and
    /// `installed`'s, wired as `chosen` settles them, with the domain `setting` records:
    /// nothing where nothing fills `proxy.front`, and no port in place of one of `unopened`.
    pub(super) fn of(
        (manifest, installed, chosen): (&Manifest, &[Installed], &Chosen),
        setting: &dyn Fn(&str) -> Option<String>,
        unopened: &BTreeSet<String>,
    ) -> Option<Self> {
        let proxy = crate::wiring::Fillers::of(manifest, installed, chosen, None)
            .proxy()?
            .id
            .clone();
        let domain = setting(lemonfiber_manifest::container::DOMAIN);
        Some(Self {
            proxy,
            lan: crate::plugin::lan_ports(&manifest.services, installed, unopened),
            named: crate::door::named_domain(domain.as_deref()).is_some(),
        })
    }

    /// `unit` publishing what it publishes as the proxy, where it is the proxy.
    pub(super) fn published<'a>(&self, mut unit: Unit<'a>) -> Unit<'a> {
        if unit.id != self.proxy {
            return unit;
        }
        if !self.named {
            unit.published.clear();
        }
        unit.published
            .extend(self.lan.iter().map(|port| (Tier::Household, *port, *port)));
        unit
    }
}
