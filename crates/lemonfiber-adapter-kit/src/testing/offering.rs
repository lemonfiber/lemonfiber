//! Whether an adapter's code bears out what it states it offers.

use lemonfiber_contract::conformance::cases;
use lemonfiber_contract::wire::Kind;
use lemonfiber_contract::{capabilities, Capability, Named, Reasoned, Served, Spoken};
use serde_json::Value;

use crate::Kit;

/// Every way what `kit` states it offers is not borne out by what it serves, asked of each
/// operation past the kit's own refusals; nothing where it is.
///
/// The adapter stands in front of an upstream that never answers, so an operation that
/// answers as not offered does so without its upstream having said anything. An operation is
/// asked every case its contract publishes and each of `examples` naming it, and is answered
/// where one of them comes to anything but a refusal to offer it.
///
/// An adapter's test calls it so:
/// `assert_eq!(unborne(&kit(key, in_front_of_nothing()), &[]).await, Vec::<String>::new())`.
pub async fn unborne(kit: &Kit, examples: &[(Named, Value)]) -> Vec<String> {
    let published = capabilities::all();
    let stated = kit.statement.speaks;
    let mut faults: Vec<String> = kit
        .served
        .iter()
        .filter(|served| !stated.iter().any(|spoken| of(spoken, served)))
        .map(|served| format!("{} is served and not stated", served.spoken()))
        .collect();
    for spoken in stated {
        faults.extend(misstated(spoken));
        let served = kit.served.iter().find(|served| of(spoken, served));
        let capability = published
            .iter()
            .find(|one| one.name == spoken.capability && one.major == spoken.major);
        match (served, capability) {
            (Some(served), Some(capability)) => {
                for operation in spoken.operations {
                    let answers = answered(served, capability, operation, examples).await;
                    faults.extend(departing(spoken, operation, answers));
                }
            }
            _ => faults.push(format!("{} is stated and not served", spoken.contract())),
        }
    }
    faults
}

/// Whether `served` is the contract `spoken` states.
fn of(spoken: &Spoken, served: &Served) -> bool {
    spoken.capability == served.capability && spoken.major == served.major
}

/// Every entry of `spoken` that says something of no operation it can.
fn misstated(spoken: &Spoken) -> Vec<String> {
    let astray = |said: &str, one: &Reasoned, holds: bool| {
        let name = format!("{}/{}", spoken.contract(), one.operation.operation);
        if !spoken.operations.contains(&one.operation) {
            Some(format!("{name} is {said} and is no operation of it"))
        } else if one.why.trim().is_empty() {
            Some(format!("{name} is {said} without saying why"))
        } else if holds {
            None
        } else {
            Some(format!("{name} is {said} and not offered"))
        }
    };
    let withheld = spoken
        .withheld
        .iter()
        .filter_map(|one| astray("withheld", one, true));
    let unshown = spoken
        .unshown
        .iter()
        .filter_map(|one| astray("unshown", one, spoken.offers(&one.operation)));
    let ahead = spoken.ahead.iter().filter_map(|one| {
        let is_newer = spoken.operations.contains(one) && one.since > spoken.minor;
        (!is_newer).then(|| {
            format!(
                "{}/{} is said to be answered ahead, and is no operation above the minor it declares",
                spoken.contract(),
                one.operation
            )
        })
    });
    withheld.chain(unshown).chain(ahead).collect()
}

/// Whether `served` answers `operation` of `capability` in any case, or in any of `examples`.
async fn answered(
    served: &Served,
    capability: &Capability,
    operation: &Named,
    examples: &[(Named, Value)],
) -> bool {
    let asks = cases(capability)
        .into_iter()
        .filter(|case| case.keyed && case.operation.name == operation.operation)
        .map(|case| (case.asks, case.operation.bounds.deadline))
        .collect::<Vec<_>>();
    let deadline = asks.first().map(|(_, deadline)| *deadline);
    let given = examples
        .iter()
        .filter(|(named, _)| named == operation)
        .filter_map(|(_, asks)| Some((asks.clone(), deadline?)));
    for (body, deadline) in asks.into_iter().chain(given) {
        let asked = served.dispatch(operation.operation, body.to_string().into_bytes());
        let refused = matches!(
            tokio::time::timeout(deadline, asked).await,
            Ok(Err(refusal)) if matches!(refusal.kind, Kind::Unsupported | Kind::NotKnown)
        );
        if !refused {
            return true;
        }
    }
    false
}

/// How `operation` departs from what `spoken` states of it, where the adapter `answers` it or
/// does not.
fn departing(spoken: &Spoken, operation: &Named, answers: bool) -> Option<String> {
    let name = format!("{}/{}", spoken.contract(), operation.operation);
    if spoken.offers(operation) {
        (!answers).then(|| format!("{name} is offered, and refused in every case it was asked"))
    } else if spoken.ahead.contains(operation) {
        (!answers)
            .then(|| format!("{name} is said to be answered ahead, and refused in every case"))
    } else if !answers {
        None
    } else if spoken.withholds(operation.operation).is_some() {
        Some(format!("{name} is withheld, and answered"))
    } else {
        Some(format!(
            "{name} is answered, and came at minor {}, and the adapter declares {}",
            operation.since,
            spoken.declared()
        ))
    }
}

#[cfg(test)]
mod tests;
