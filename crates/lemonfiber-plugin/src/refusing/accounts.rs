//! Where a service's accounts are kept: the siblings whose mount trees keep the ones that
//! decide who holds a service claimed over `owner.claim`, and the host outside the stack that
//! holds the household's.

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::owner::claim;

use crate::Violation;
use crate::schema::{Manifest, Service};

/// Whether `service` declaring `accounts_in` is one a speaker of `owner.claim@1` among the
/// services of `manifest` claims, and whether each service it names is another of them that
/// declares a `mount`.
pub(super) fn kept(manifest: &Manifest, service: &Service, found: &mut Vec<Violation>) {
    if service.accounts_in.is_empty() {
        return;
    }
    let refused = |message: String| Violation {
        location: format!("service {}.accounts_in", service.id),
        message,
    };
    let claimed = manifest.services.iter().any(|speaker| {
        speaker.speaks_claim() && speaker.fronts.as_ref().unwrap_or(&speaker.id) == &service.id
    });
    if !claimed {
        found.push(refused(format!(
            "is declared on a service no speaker of {} claims, so no account decides who holds it",
            lemonfiber_contract::spoken(claim::CAPABILITY, claim::MAJOR)
        )));
    }
    for named in &service.accounts_in {
        let sibling = manifest
            .services
            .iter()
            .find(|other| other.id != service.id && other.id == *named);
        match sibling {
            None => found.push(refused(format!(
                "names {named}, which is no other service of this plugin"
            ))),
            Some(sibling) if sibling.mount.is_empty() => found.push(refused(format!(
                "names {named}, which declares no mount and so has no mount tree to keep them in"
            ))),
            Some(_) => {}
        }
    }
}

/// Whether `service` declaring `accounts_at` answers `identity.source@1`, and names a DNS name
/// it says it reaches.
pub(super) fn elsewhere(service: &Service, found: &mut Vec<Violation>) {
    let Some(host) = &service.accounts_at else {
        return;
    };
    let mut refused = |message: String| {
        found.push(Violation {
            location: format!("service {}.accounts_at", service.id),
            message,
        });
    };
    if !lemonfiber_contract::speaks(&service.speaks, source::CAPABILITY, source::MAJOR) {
        refused(format!(
            "is declared on a service that does not speak {}, so it answers for no account",
            lemonfiber_contract::spoken(source::CAPABILITY, source::MAJOR)
        ));
    }
    if !super::fronting::dns_name(host) {
        refused(format!("says {host}, which is not a DNS name"));
    }
    let reaches = service.reaches.as_deref().unwrap_or_default();
    if !reaches
        .split(|mark: char| mark.is_whitespace() || mark == ',')
        .any(|named| named == host)
    {
        refused(format!(
            "says {host}, which is not in what the service reaches"
        ));
    }
}

#[cfg(test)]
mod tests;
