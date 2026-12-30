//! A service a proof its plugin owes is asked of, held back from every start.

use super::{carried, entry, project, sequence};
use crate::test_support::{a_mark, a_placed, an_installed};

/// A plugin with a guard and an adapter speaking a contract, owing the adapter's proof
/// that it speaks it where `owed`, asked of it and not held where `asked`.
fn owing(owed: bool, asked: bool) -> crate::plugin::Installed {
    let mut adapter = a_placed("tunnel-adapter", &[], Some(18080));
    adapter.speaks = vec!["network.egress-guard@1".to_owned()];
    let mut one = an_installed("tunnelled", vec![a_placed("tunnel", &[], None), adapter]);
    if owed {
        one.owed = vec![crate::plugin::speaking("tunnel-adapter").proof];
    }
    if asked {
        one.marked = vec![a_mark("tunnel-adapter")];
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
fn a_service_whose_owed_proof_did_not_hold_is_written_where_no_start_reaches_it() {
    let waiting = crate::project::WAITING.to_owned();
    let owed = owing(true, true);
    assert!(profiles(&owed, "tunnel-adapter").contains(&waiting));
    assert!(!profiles(&owed, "tunnel").contains(&waiting));
    for (still, asked) in [(true, false), (false, true), (false, false)] {
        let reached = owing(still, asked);
        assert!(!profiles(&reached, "tunnel-adapter").contains(&waiting));
    }
}
