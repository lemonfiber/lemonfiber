//! Which of a plugin's services may name the API it answers the stack's other services in,
//! and what an upstream an adapter fronts files.

use crate::schema::Service;
use crate::Violation;

/// Whether a service naming its native API names one word, and is the upstream another
/// service of the same plugin fronts.
pub(super) fn native(service: &Service, services: &[Service], found: &mut Vec<Violation>) {
    let Some(native) = service.native.as_deref() else {
        return;
    };
    let location = format!("service {}.native", service.id);
    if !lemonfiber_manifest::container::is_api_name(native) {
        found.push(Violation {
            location: location.clone(),
            message: format!(
                "names {native}, and the API a service answers in is named in one lowercase \
                 word"
            ),
        });
    }
    if !fronted(service, services) {
        found.push(Violation {
            location,
            message: "names the API this service answers in, which only the upstream another \
                      service of this plugin fronts may name"
                .to_owned(),
        });
    } else if solves(service, services) && !fenced(service) {
        found.push(Violation {
            location: format!("service {}.network", service.id),
            message: format!(
                "is the challenge solver this plugin fills {SOLVES} with and is not fenced, \
                 and an indexer hands it the addresses it fetches directly, past the adapter's \
                 screen: declare network = {{ fenced = true }}"
            ),
        });
    }
}

/// The capability whose filler an indexer hands the addresses it fetches.
const SOLVES: &str = lemonfiber_contract::capabilities::indexer::proxy::CAPABILITY;

/// Whether an adapter of the same plugin fronting `service` fills [`SOLVES`].
fn solves(service: &Service, services: &[Service]) -> bool {
    services.iter().any(|adapter| {
        adapter.fronts.as_deref() == Some(&service.id)
            && adapter.provides.iter().any(|provided| provided == SOLVES)
    })
}

/// Whether `service` runs inside the fence.
fn fenced(service: &Service) -> bool {
    service
        .network
        .as_ref()
        .is_some_and(|network| network.fenced)
}

/// The longest DNS name, and the longest label in one.
const DNS_MOST: (usize, usize) = (253, 63);

/// Whether `host` is a DNS name of at least two labels, each of letters, digits and `-`
/// that neither begins nor ends with `-`.
pub(super) fn dns_name(host: &str) -> bool {
    let (most, label_most) = DNS_MOST;
    let labels: Vec<&str> = host.split('.').collect();
    host.len() <= most
        && labels.len() >= 2
        && labels.iter().all(|label| {
            (1..=label_most).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

/// Whether an adapter speaking a contract whose cases are asked once for each media type
/// fronts an upstream that declares media types, and the ones the adapter declares where it
/// declares any: its cases are asked for the upstream's, so an upstream declaring none is
/// asked none of them, and one declaring others is asked other ones.
pub(super) fn filed(service: &Service, services: &[Service], found: &mut Vec<Violation>) {
    let Some(upstream) = service
        .fronts
        .as_deref()
        .and_then(|fronted| services.iter().find(|one| one.id == fronted))
    else {
        return;
    };
    let bound: Vec<String> = lemonfiber_contract::capabilities::all()
        .iter()
        .filter(|capability| {
            lemonfiber_contract::speaks(&service.speaks, capability.name, capability.major)
                && capability
                    .operations
                    .iter()
                    .any(|operation| !operation.filed.is_empty())
        })
        .map(|capability| lemonfiber_contract::spoken(capability.name, capability.major))
        .collect();
    if bound.is_empty() {
        return;
    }
    let mut theirs = upstream.media_types.clone();
    let mut ours = service.media_types.clone();
    theirs.sort();
    ours.sort();
    if theirs.is_empty() || (!ours.is_empty() && theirs != ours) {
        let declared = if theirs.is_empty() {
            "no media types".to_owned()
        } else {
            format!("{theirs:?}")
        };
        let wanted = if ours.is_empty() {
            "the media types it files".to_owned()
        } else {
            format!("media_types = {:?}", service.media_types)
        };
        found.push(Violation {
            location: format!("service {}.media_types", upstream.id),
            message: format!(
                "declares {declared}, and {} speaks {}, whose cases are asked once for each \
                 media type the upstream it fronts files: declare {wanted} on the [[service]] {}",
                service.id,
                bound.join(" and "),
                upstream.id
            ),
        });
    }
}

/// Whether another of `services` fronts `service`.
fn fronted(service: &Service, services: &[Service]) -> bool {
    services
        .iter()
        .any(|adapter| adapter.id != service.id && adapter.fronts.as_deref() == Some(&service.id))
}

#[cfg(test)]
mod tests;
