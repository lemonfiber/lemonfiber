//! Which services a grant starts again.

use lemonfiber_manifest::container::Value;

use crate::plugin::{Grant, Installed, Owner};

/// Each service of `one` that `grant` starts again where it is given or ended: each whose
/// environment reads a secret of the service whose credential it is, and the one it lets
/// reach the core, whose fence is created again; none for the operator's own, which crosses
/// over a contract and never in an environment.
pub(super) fn readers(one: &Installed, grant: &Grant) -> Vec<String> {
    let of = match &grant.owner {
        Owner::Service(of) => of,
        Owner::Operator => return Vec::new(),
        Owner::Core => {
            return grant
                .reaching()
                .filter(|service| one.services.iter().any(|placed| placed.service == *service))
                .map(str::to_owned)
                .into_iter()
                .collect()
        }
    };
    let crossing: Vec<&str> = one
        .declared
        .secrets
        .iter()
        .filter(|secret| secret.of == *of)
        .map(|secret| secret.id.as_str())
        .collect();
    one.services
        .iter()
        .filter(|placed| {
            placed.fields.env.values().any(|value| {
                matches!(value, Value::Secret(named) if crossing.contains(&named.secret.as_str()))
            })
        })
        .map(|placed| placed.service.clone())
        .collect()
}
