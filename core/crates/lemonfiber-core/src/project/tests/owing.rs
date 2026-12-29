//! A service a proof its plugin owes is asked of, held back from every start.

use super::{carried, entry, project, sequence};
use crate::test_support::{a_placed, an_installed};

/// A plugin with a guard and an adapter speaking a contract, owing the adapter's proof
/// that it speaks it where `owed`.
fn owing(owed: bool) -> crate::plugin::Installed {
    let mut adapter = a_placed("tunnel-adapter", &[], Some(18080));
    adapter.speaks = vec!["network.egress-guard@1".to_owned()];
    let mut one = an_installed("tunnelled", vec![a_placed("tunnel", &[], None), adapter]);
    if owed {
        one.owed = vec![crate::plugin::speaking("tunnel-adapter").proof];
    }
    one
}

/// The profiles `id` is written under in the project `installed` comes to.
fn profiles(installed: &crate::plugin::Installed, id: &str) -> Vec<String> {
    sequence(
        &entry(&project(&carried(), std::slice::from_ref(installed)), id),
        "profiles",
    )
}

#[test]
fn a_service_owed_a_proof_is_written_where_no_start_reaches_it_until_the_proof_holds() {
    let waiting = crate::project::WAITING.to_owned();
    let owed = owing(true);
    assert!(profiles(&owed, "tunnel-adapter").contains(&waiting));
    assert!(!profiles(&owed, "tunnel").contains(&waiting));
    let paid = owing(false);
    assert!(!profiles(&paid, "tunnel-adapter").contains(&waiting));
}
