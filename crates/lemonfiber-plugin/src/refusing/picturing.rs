//! The service whose page shows the pictures lemonfiber gives a dashboard.

use lemonfiber_contract::capabilities::dashboard::show;

use crate::schema::{Manifest, Service};
use crate::Violation;

/// Whether `service` declaring `pictures` is the one whose page a speaker of
/// `dashboard.show@1` among the services of `manifest` applies: the service that speaker
/// fronts, or the speaker itself where it fronts none.
pub(super) fn shown(manifest: &Manifest, service: &Service, found: &mut Vec<Violation>) {
    let applied = manifest.services.iter().any(|speaker| {
        lemonfiber_contract::speaks(&speaker.speaks, show::CAPABILITY, show::MAJOR)
            && speaker.fronts.as_ref().unwrap_or(&speaker.id) == &service.id
    });
    if service.pictures.is_some() && !applied {
        found.push(Violation {
            location: format!("service {}.pictures", service.id),
            message: format!(
                "is declared on a service whose page no speaker of {} applies, so lemonfiber \
                 has no pictures to give it",
                lemonfiber_contract::spoken(show::CAPABILITY, show::MAJOR)
            ),
        });
    }
}

#[cfg(test)]
mod tests;
