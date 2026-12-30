//! A request service an adapter fronts publishes no port until its owner exists, so whatever
//! an install asks it is asked from inside its own network.

use lemonfiber_contract::capabilities::request::intake;

use crate::schema::Manifest;
use crate::Violation;

/// Whether nothing an install asks a service that an adapter speaking `request.intake@1`
/// fronts needs a port of it: no proof of it sends a header, which the asking from inside its
/// network sends none of, and no recipe an install runs calls it.
pub(super) fn unreached(manifest: &Manifest, found: &mut Vec<Violation>) {
    let fronted: Vec<&str> = manifest
        .services
        .iter()
        .filter(|service| {
            lemonfiber_contract::speaks(&service.speaks, intake::CAPABILITY, intake::MAJOR)
        })
        .filter_map(|service| service.fronts.as_deref())
        .collect();
    let why = "publishes no port until its owner exists";
    for proof in &manifest.proofs {
        let of = proof
            .service
            .as_deref()
            .or(match manifest.services.as_slice() {
                [only] => Some(only.id.as_str()),
                _ => None,
            });
        let headed = proof
            .request
            .as_ref()
            .is_some_and(|request| !request.headers.is_empty());
        if let Some(of) = of.filter(|of| headed && fronted.contains(of)) {
            found.push(Violation {
                location: format!("proof {}.request.headers", proof.id),
                message: format!(
                    "asks {of}, a request service that {why}, so an install asks it from inside \
                     its own network, which sends no header"
                ),
            });
        }
    }
    let installing = manifest
        .recipes
        .iter()
        .filter(|recipe| recipe.on == crate::schema::On::Install);
    for recipe in installing {
        for step in &recipe.steps {
            let to = step.call.to.as_str();
            if fronted.contains(&to) {
                found.push(Violation {
                    location: format!("recipe {}.step {}.call.to", recipe.id, step.id),
                    message: format!(
                        "calls {to}, a request service that {why}, and an install runs this \
                         before then; call the service that fronts it instead"
                    ),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
