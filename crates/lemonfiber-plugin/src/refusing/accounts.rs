//! The siblings whose mount trees keep the accounts that decide who holds a service claimed
//! over `owner.claim`.

use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_manifest::container::beneath;

use crate::schema::{Manifest, Service};
use crate::Violation;

/// Whether `service` declaring `accounts_in` is one a speaker of `owner.claim@1` among the
/// services of `manifest` claims, and whether each service it names is another of them that
/// declares a `mount` and rebuilds nothing beneath one.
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
            Some(sibling) => found.extend(rebuilt(sibling, service)),
        }
    }
}

/// Each path `sibling`, which keeps the accounts of `service`, says it rebuilds beneath a mount:
/// a backup would leave it out and a restore take it away, and the accounts with it.
fn rebuilt<'a>(sibling: &'a Service, service: &'a Service) -> impl Iterator<Item = Violation> + 'a {
    let paths = sibling.rebuilt.iter();
    paths
        .filter(|path| beneath(&sibling.mount, path).is_some())
        .map(|path| Violation {
            location: format!("service {}.rebuilt", sibling.id),
            message: format!(
                "names {path}, which lies where {} keeps the accounts that decide who holds it",
                service.id
            ),
        })
}

#[cfg(test)]
mod tests;
