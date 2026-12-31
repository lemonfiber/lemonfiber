//! What a plugin's adapter service says it offers of the contracts it speaks.

use lemonfiber_contract::{declared, Capability, Declared, Offered};
use lemonfiber_manifest::container::undescribed;

use crate::schema::Service;
use crate::Violation;

/// Whether the service, where it says what it offers, says it of each contract it speaks and
/// of no other, naming operations the minor it declares holds, and says why of each one no
/// recording shows.
pub(super) fn offered(service: &Service, found: &mut Vec<Violation>) {
    if service.offers.is_empty() {
        return;
    }
    let at = format!("service {}.offers", service.id);
    let spoken: Vec<Declared<'_>> = service
        .speaks
        .iter()
        .filter_map(|named| declared(named))
        .collect();
    let published = lemonfiber_contract::capabilities::all();
    let mut refuse = |message: String| {
        found.push(Violation {
            location: at.clone(),
            message,
        });
    };
    for one in &spoken {
        let contract = lemonfiber_contract::spoken(one.capability, one.major);
        if !service.offers.contains_key(&contract) {
            refuse(format!(
                "says nothing of {contract}, which the service speaks"
            ));
        }
    }
    for (contract, offered) in &service.offers {
        let named = spoken
            .iter()
            .find(|one| lemonfiber_contract::spoken(one.capability, one.major) == *contract);
        let Some(named) = named else {
            refuse(format!(
                "names {contract:?}, which the service does not speak"
            ));
            continue;
        };
        let held = published
            .iter()
            .find(|one| one.name == named.capability && one.major == named.major);
        for said in held.map_or_else(Vec::new, |held| outside(offered, held, named.minor)) {
            refuse(format!("{contract} {said}"));
        }
    }
}

/// Every way `offered` says something of an operation of `held` that an adapter declaring
/// `minor` cannot.
fn outside(offered: &Offered, held: &Capability, minor: u32) -> Vec<String> {
    let known = |operation: &str| {
        held.operations
            .iter()
            .any(|one| one.name == operation && one.since <= minor)
    };
    let unknown = offered
        .operations
        .iter()
        .filter(|operation| !known(operation))
        .map(|operation| format!("offers {operation:?}, which minor {minor} of it does not hold"));
    let unoffered = offered
        .unshown
        .keys()
        .filter(|operation| !offered.operations.contains(*operation))
        .map(|operation| format!("says no recording shows {operation:?}, and does not offer it"));
    let unsaid = offered
        .unshown
        .iter()
        .filter(|(_, why)| why.trim().is_empty())
        .map(|(operation, _)| format!("says no recording shows {operation:?}, and not why"));
    let undescribed = offered
        .unshown
        .iter()
        .filter(|(_, why)| !why.trim().is_empty())
        .filter_map(|(operation, why)| {
            let said = undescribed(why)?;
            Some(format!(
                "says why no recording shows {operation:?} in words it cannot: it {said}"
            ))
        });
    unknown
        .chain(unoffered)
        .chain(unsaid)
        .chain(undescribed)
        .collect()
}

#[cfg(test)]
mod tests;
