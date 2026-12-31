//! Each service that runs inside the network of a guard no one service fills.

use super::{Placed, Topology};

/// A service that runs inside the network of whatever fills a capability, where no one
/// service does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guardless {
    /// The service.
    pub service: String,
    /// The capability its guard fills.
    pub capability: String,
    /// Every service that can be chosen to fill it: none where nothing here does.
    pub candidates: Vec<String>,
}

impl Topology {
    /// This topology with each of `guardless` placed on no network.
    #[must_use]
    pub(crate) fn withholding(mut self, guardless: Vec<Guardless>) -> Self {
        for one in &guardless {
            self.placed.insert(one.service.clone(), Placed::Nowhere);
        }
        self.guardless = guardless;
        self
    }
}
