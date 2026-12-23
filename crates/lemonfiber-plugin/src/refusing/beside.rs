//! The sibling a service runs only beside: another service of its plugin, which it is
//! started, stopped and held back with.

use crate::schema::{Manifest, Service};
use crate::Violation;

/// Whether the sibling `service` names in `with` is another service of `manifest`, and
/// whether following `with` from service to service comes back to `service`.
pub(super) fn beside(manifest: &Manifest, service: &Service, found: &mut Vec<Violation>) {
    let Some(named) = service.with.as_deref() else {
        return;
    };
    let refused = |what: &str| Violation {
        location: format!("service {}.with", service.id),
        message: format!("names {named}, which {what}"),
    };
    let sibling = |id: &str| manifest.services.iter().find(|other| other.id == id);
    if named == service.id || sibling(named).is_none() {
        found.push(refused("is no other service of this plugin"));
        return;
    }
    let mut followed: Vec<&str> = Vec::new();
    let mut next = Some(named);
    while let Some(id) = next {
        if id == service.id {
            found.push(refused(
                "runs beside services that, followed through with, come back to this one",
            ));
            return;
        }
        if followed.contains(&id) {
            return;
        }
        followed.push(id);
        next = sibling(id).and_then(|one| one.with.as_deref());
    }
}

#[cfg(test)]
mod tests;
