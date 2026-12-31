//! The places callers are heard out in that are not known yet, no more than half of them for
//! one address.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many there are.
pub(crate) const PLACES: usize = 16;

/// How many one address has at most.
pub(crate) const OF_ONE: usize = PLACES / 2;

/// How many bits of an IPv6 address name the network one caller has to itself.
const NETWORK: u32 = 64;

/// The places, and how many each address holds.
#[derive(Clone, Default)]
pub(crate) struct Places(Arc<Mutex<HashMap<IpAddr, usize>>>);

/// One of them, given back when it is dropped.
pub(crate) struct Place {
    places: Places,
    of: IpAddr,
}

impl Places {
    fn held(&self) -> MutexGuard<'_, HashMap<IpAddr, usize>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A place for a caller at `from`, where there is one for it.
    pub(crate) fn take(&self, from: IpAddr) -> Option<Place> {
        let of = one(from);
        let mut held = self.held();
        let own = held.get(&of).copied().unwrap_or_default();
        (own < OF_ONE && held.values().sum::<usize>() < PLACES).then(|| {
            held.insert(of, own + 1);
            Place {
                places: self.clone(),
                of,
            }
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut held = self.places.held();
        let left = held.remove(&self.of).unwrap_or_default().saturating_sub(1);
        if left > 0 {
            held.insert(self.of, left);
        }
    }
}

/// What a caller at `from` is counted as: its address, and in IPv6 its whole network.
fn one(from: IpAddr) -> IpAddr {
    match from.to_canonical() {
        IpAddr::V6(six) => {
            let network = u128::from(six) >> NETWORK << NETWORK;
            IpAddr::V6(network.into())
        }
        four @ IpAddr::V4(_) => four,
    }
}

#[cfg(test)]
mod tests;
