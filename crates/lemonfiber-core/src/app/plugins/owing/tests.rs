use super::due;
use crate::test_support::{a_placed, an_installed};

/// A plugin with an adapter speaking a contract and its upstream, owing `owed`.
fn owing(owed: &[&str]) -> crate::plugin::Installed {
    let mut adapter = a_placed("tunnel-adapter", &["network.egress-guard"], Some(8080));
    adapter.speaks = vec!["network.egress-guard@1".to_owned()];
    let mut one = an_installed("tunnelled", vec![a_placed("tunnel", &[], None), adapter]);
    one.owed = owed.iter().map(|id| (*id).to_owned()).collect();
    one
}

/// The ids of what `one` owes the services `started`.
fn ids(one: &crate::plugin::Installed, started: &[&str]) -> Vec<String> {
    let started: Vec<String> = started.iter().map(|one| (*one).to_owned()).collect();
    due(one, &started)
        .into_iter()
        .map(|proof| proof.proof)
        .collect()
}

#[test]
fn a_proof_is_due_only_where_it_is_owed_and_its_service_was_started() {
    let one = owing(&["tunnel-adapter-speaks"]);
    assert_eq!(
        ids(&one, &["tunnel-adapter"]),
        vec!["tunnel-adapter-speaks"]
    );
    assert!(ids(&one, &["tunnel"]).is_empty());
    assert!(ids(&owing(&[]), &["tunnel-adapter"]).is_empty());
}
