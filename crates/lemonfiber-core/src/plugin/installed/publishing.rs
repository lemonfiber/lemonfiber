//! Where an installed service is reached: the ports it publishes on the host, the one it
//! speaks its contracts on inside its container, and the egress guard it runs inside.

use lemonfiber_manifest::container::Posture;

use super::{Placed, Reached};
use crate::fence::Rules;

impl Placed {
    /// The port inside its container it speaks its contracts on: the one it declared,
    /// or where it listens; nothing where it speaks no contract.
    #[must_use]
    pub fn contract_port(&self) -> Option<u16> {
        if self.speaks.is_empty() {
            return None;
        }
        self.contract.or(self.listens)
    }

    /// Whether it reaches outside the machine only through the egress written beside it,
    /// so nothing of it is published on the host.
    #[must_use]
    pub const fn egressed(&self) -> bool {
        self.fields.egress.is_some()
    }

    /// The egress guard it fronts, where it runs inside it.
    #[must_use]
    pub fn inside(&self) -> Option<&str> {
        self.fields
            .network
            .as_ref()
            .is_some_and(|network| network.fronted)
            .then_some(self.fronts.as_deref())
            .flatten()
    }

    /// The port this machine reaches the service on, where it publishes one.
    ///
    /// Nothing where it publishes none, which is a service with no listener rather
    /// than one on an address nobody wrote down — so a proof against it has nowhere
    /// to ask rather than somewhere to guess — and nothing where it declares egress,
    /// whose port only the stack's proxy reaches, over a network of the stack's own.
    #[must_use]
    pub fn published(&self) -> Option<u16> {
        self.reached
            .as_ref()
            .filter(|_| !self.egressed())
            .map(Reached::port)
    }

    /// The port the stack's proxy publishes on the household network in its place, where it
    /// declares egress on the household tier; a `proxied` one is reached by its name alone.
    #[must_use]
    pub fn lan(&self) -> Option<u16> {
        match self.reached.as_ref() {
            Some(Reached::Household { port, .. }) if self.egressed() => Some(*port),
            _ => None,
        }
    }

    /// Whether it publishes a port on the host: one it is reached on, a further one, the
    /// contract port it speaks on, or its exporter's.
    #[must_use]
    pub fn publishes(&self) -> bool {
        self.ports().next().is_some()
            || self.contract_port().is_some()
            || (!self.egressed() && self.fields.metrics.is_some())
    }

    /// Whether it runs behind a fence for what it declares and publishes itself, with the
    /// operator's settings as `setting` answers.
    #[must_use]
    pub fn fenced(&self, setting: &dyn Fn(&str) -> Option<String>) -> bool {
        let network = self.fields.network.as_ref();
        let sharing = network.is_some_and(|network| network.fronted || network.via().is_some());
        let publishing = self.fields.posture == Posture::Confined && self.publishes() && !sharing;
        Rules::holding(
            publishing,
            network.and_then(|network| Rules::declared(network, setting)),
        )
        .is_some()
    }

    /// Every port it publishes on the host: the one it is reached on, then each further one.
    pub fn ports(&self) -> impl Iterator<Item = u16> + '_ {
        let further = if self.egressed() {
            &[][..]
        } else {
            &self.fields.publish[..]
        };
        lemonfiber_manifest::container::published(self.published(), further)
    }
}
