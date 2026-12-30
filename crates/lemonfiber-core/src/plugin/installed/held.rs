//! What of an installed plugin's belongs to whoever comes to it first.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::request::intake;

use super::{Installed, Placed};

impl Installed {
    /// The id of each of its services that an adapter of its speaking `request.intake@1` fronts.
    #[must_use]
    pub(crate) fn requested(&self) -> BTreeSet<&str> {
        self.services
            .iter()
            .filter(|placed| placed.answers(intake::CAPABILITY, intake::MAJOR))
            .filter_map(|placed| placed.fronts.as_deref())
            .collect()
    }

    /// The id of each code `placed`, one of its services, is claimed with, or is handed to
    /// claim the service it fronts with.
    #[must_use]
    pub(crate) fn codes(&self, placed: &Placed) -> BTreeSet<String> {
        let handed = |one: &Placed, id: &str| one.upstream.values().any(|handed| handed == id);
        self.declared
            .secrets
            .iter()
            .filter(|secret| secret.lapses_s.is_some())
            .filter(|secret| {
                handed(placed, &secret.id)
                    || self.services.iter().any(|one| {
                        one.fronts.as_deref() == Some(placed.service.as_str())
                            && handed(one, &secret.id)
                    })
            })
            .map(|secret| secret.id.clone())
            .collect()
    }
}
