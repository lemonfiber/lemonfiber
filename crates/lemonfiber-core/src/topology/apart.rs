//! A pair of services on no network that anything else is on.

use std::collections::BTreeSet;

use super::{Placed, Topology};

impl Topology {
    /// These networks with each of `pair` taken off every one that a service outside it is on, so
    /// they reach each other and nothing in the project reaches either, whatever it holds.
    #[must_use]
    pub fn apart(mut self, pair: &[&str]) -> Self {
        let hosts: BTreeSet<String> = pair
            .iter()
            .map(|id| self.namespace(id).unwrap_or(id).to_owned())
            .collect();
        let shared: BTreeSet<String> = self
            .placed
            .iter()
            .filter(|(id, _)| !hosts.contains(*id))
            .filter_map(|(_, placed)| placed.on())
            .flat_map(|on| on.keys().cloned())
            .collect();
        for host in &hosts {
            let Some(placed) = self.placed.get_mut(host) else {
                continue;
            };
            if let Placed::On(on) = placed {
                on.retain(|network, _| !shared.contains(network));
                if on.is_empty() {
                    *placed = Placed::Nowhere;
                }
            }
        }
        self
    }
}

#[cfg(test)]
mod tests;
