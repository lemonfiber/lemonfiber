//! Where an installed service is reached on the host: the ports it publishes there, and
//! the one it speaks its contracts on inside its container.

use super::{Placed, Reached};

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

    /// Whether it publishes a port on the host: one it is reached on, a further one, or the
    /// contract port it speaks on.
    #[must_use]
    pub fn publishes(&self) -> bool {
        self.ports().next().is_some() || (self.listens.is_some() && !self.speaks.is_empty())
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
