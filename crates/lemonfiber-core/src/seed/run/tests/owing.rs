//! A service a proof its plugin owes is asked of, asked and restarted by no pass.

use crate::test_support::{a_placed, an_installed};

#[test]
fn a_service_owed_a_proof_is_held_out_of_what_a_pass_asks_and_restarts() {
    let mut adapter = a_placed("tunnel-adapter", &["network.egress-guard"], Some(18080));
    adapter.speaks = vec!["network.egress-guard@1".to_owned()];
    let mut owed = an_installed("tunnelled", vec![a_placed("tunnel", &[], None), adapter]);
    owed.owed = vec![crate::plugin::speaking("tunnel-adapter").proof];
    let mut paid = owed.clone();
    paid.owed.clear();
    let mut installed = vec![owed, paid];
    installed[1].plugin = "paid".to_owned();
    let mut services = Vec::new();

    super::super::withholding::held_out(&mut services, &mut installed, &[]);

    let kept: Vec<(&str, Vec<&str>)> = installed
        .iter()
        .map(|one| (one.plugin.as_str(), one.service_ids()))
        .collect();
    assert_eq!(
        kept,
        vec![
            ("tunnelled", vec!["tunnel"]),
            ("paid", vec!["tunnel", "tunnel-adapter"]),
        ]
    );
}
