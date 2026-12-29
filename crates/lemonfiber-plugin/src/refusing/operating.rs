//! A service the operator may run in the place of lemonfiber's own, which only an adapter
//! speaking `server.connect` can connect.

use lemonfiber_contract::capabilities::server::connect;

use crate::schema::{Manifest, Service};
use crate::Violation;

/// Whether `service` declaring `own` is one a speaker of `server.connect@1` among the
/// services of `manifest` fronts.
pub(super) fn connected(manifest: &Manifest, service: &Service, found: &mut Vec<Violation>) {
    if service.own.is_none() {
        return;
    }
    let spoken_for = manifest.services.iter().any(|adapter| {
        adapter.fronts.as_deref() == Some(service.id.as_str())
            && lemonfiber_contract::speaks(&adapter.speaks, connect::CAPABILITY, connect::MAJOR)
    });
    if !spoken_for {
        found.push(Violation {
            location: format!("service {}.own", service.id),
            message: format!(
                "is declared on a service no adapter speaking {} fronts, so nothing could \
                 connect the operator's own",
                lemonfiber_contract::spoken(connect::CAPABILITY, connect::MAJOR)
            ),
        });
    }
}

#[cfg(test)]
mod tests;
