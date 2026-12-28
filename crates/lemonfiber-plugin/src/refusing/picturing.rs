//! The service whose page shows the pictures lemonfiber gives a dashboard, held to saying
//! where they are served from by an install and an update. A dashboard installed before is
//! not held to it: its record is read, and never its manifest again.

use lemonfiber_contract::capabilities::dashboard::show;

use crate::schema::{Manifest, Service};
use crate::Violation;

/// Whether `service` declares `pictures` where, and only where, it is the one whose page a
/// speaker of `dashboard.show@1` among the services of `manifest` applies: the service that
/// speaker fronts, or the speaker itself where it fronts none.
pub(super) fn shown(manifest: &Manifest, service: &Service, found: &mut Vec<Violation>) {
    let applied = manifest.services.iter().any(|speaker| {
        lemonfiber_contract::speaks(&speaker.speaks, show::CAPABILITY, show::MAJOR)
            && speaker.fronts.as_ref().unwrap_or(&speaker.id) == &service.id
    });
    let spoken = lemonfiber_contract::spoken(show::CAPABILITY, show::MAJOR);
    let message = match (applied, service.pictures.is_some()) {
        (true, false) => format!(
            "is missing on the service whose page a speaker of {spoken} applies, so its page \
             would ask another host for each picture it shows"
        ),
        (false, true) => format!(
            "is declared on a service whose page no speaker of {spoken} applies, so lemonfiber \
             has no pictures to give it"
        ),
        (true, true) | (false, false) => return,
    };
    found.push(Violation {
        location: format!("service {}.pictures", service.id),
        message,
    });
}

#[cfg(test)]
mod tests;
