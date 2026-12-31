//! Where a service that speaks a contract answers, and for which service.

use lemonfiber_conformance::Speaker;
use lemonfiber_contract::capabilities::owner::claim;

use super::{Manifest, Service};

impl Manifest {
    /// Each service that speaks a contract, as the conformance judge asks of it: what it
    /// speaks, and what the upstream it answers for is pinned at and files.
    #[must_use]
    pub fn speakers(&self) -> Vec<Speaker> {
        self.services
            .iter()
            .filter(|service| !service.speaks.is_empty())
            .map(|service| {
                let upstream = self.upstream_of(service);
                Speaker {
                    service: service.id.clone(),
                    speaks: service.speaks.clone(),
                    offers: service.offers.clone(),
                    pinned: upstream.map(|one| format!("{}@{}", one.image, one.digest)),
                    files: upstream
                        .map(|one| one.media_types.clone())
                        .unwrap_or_default(),
                    accounts_elsewhere: service.accounts_at.is_some(),
                }
            })
            .collect()
    }

    /// The service `speaker` answers its contracts for: the one it `fronts`, or itself
    /// where it fronts none; nothing where it names one the manifest does not declare.
    #[must_use]
    pub fn upstream_of<'a>(&'a self, speaker: &'a Service) -> Option<&'a Service> {
        match speaker.fronts.as_deref() {
            None => Some(speaker),
            Some(fronted) => self.services.iter().find(|one| one.id == fronted),
        }
    }
}

impl Service {
    /// Whether it speaks `owner.claim@1`, over which the service it fronts, or itself where
    /// it fronts none, is claimed.
    #[must_use]
    pub fn speaks_claim(&self) -> bool {
        lemonfiber_contract::speaks(&self.speaks, claim::CAPABILITY, claim::MAJOR)
    }

    /// The port inside its container it speaks its contracts on: [`Self::contract`], or
    /// [`Self::listens`] where it declares none; nothing where it speaks no contract.
    #[must_use]
    pub fn contract_port(&self) -> Option<u16> {
        if self.speaks.is_empty() {
            return None;
        }
        self.contract.or(self.listens)
    }
}
