//! The services that contest a capability: several provide it and nobody chose between them.

use super::{Filler, Fillers};

impl Fillers {
    /// Every service providing `capability` where several do and nobody has chosen between
    /// them, so none fills it; none otherwise.
    #[must_use]
    pub(crate) fn contesting(&self, capability: &str) -> Vec<&Filler> {
        let providing: Vec<&Filler> = self
            .services()
            .filter(|one| one.provides.iter().any(|provided| provided == capability))
            .filter(|one| !self.passed_over(one))
            .collect();
        if providing.len() < 2 || self.filling(capability).is_some() {
            return Vec::new();
        }
        providing
    }
}
