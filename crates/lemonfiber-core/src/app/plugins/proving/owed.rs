//! The proofs an install or an update owes a service it holds back until the operator
//! gives what it needs, and the services it starts and asks around them.

use crate::plugin::{Installed, Proving};

/// Each of `installed`'s services `waiting` holds back until the operator gives what it
/// needs.
pub(crate) fn held_back(waiting: &[crate::model::Waiting], installed: &Installed) -> Vec<String> {
    waiting
        .iter()
        .map(|one| one.service.clone())
        .filter(|service| {
            installed
                .services
                .iter()
                .any(|placed| &placed.service == service)
        })
        .collect()
}

/// Whether every one of `proofs` but those `owed` held, as [`super::held`] says.
pub(crate) fn held_but_owed(proofs: &[Proving], owed: &[String]) -> bool {
    let asked: Vec<Proving> = proofs
        .iter()
        .filter(|one| !owed.contains(&one.proof))
        .cloned()
        .collect();
    super::held(&asked)
}

/// Each of `proofs` asked of one of `held`, held back until the operator gives what it
/// needs, by its id: owed until the act that gives the last of that starts it.
pub(crate) fn owed(proofs: &[Proving], held: &[String]) -> Vec<String> {
    proofs
        .iter()
        .filter(|one| owing(one, held))
        .map(|one| one.proof.clone())
        .collect()
}

/// Whether `proof` is asked of one of `held`.
pub(super) fn owing(proof: &Proving, held: &[String]) -> bool {
    proof.of.as_ref().is_some_and(|of| held.contains(of))
}

/// The ids of `installed`'s services but each of `held`.
pub(super) fn unheld_services(installed: &Installed, held: &[String]) -> Vec<String> {
    installed
        .services
        .iter()
        .map(|placed| placed.service.clone())
        .filter(|service| !held.contains(service))
        .collect()
}

/// `installed` with each of its services but those of `held`.
pub(super) fn unheld(installed: &Installed, held: &[String]) -> Installed {
    Installed {
        services: installed
            .services
            .iter()
            .filter(|placed| !held.contains(&placed.service))
            .cloned()
            .collect(),
        ..installed.clone()
    }
}
