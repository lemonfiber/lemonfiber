//! A service a proof its plugin owes is asked of, asked and restarted by no pass.

use crate::test_support::{a_placed, an_installed};

#[test]
fn a_service_owed_a_proof_is_held_out_of_what_a_pass_asks_and_restarts() {
    let mut adapter = a_placed("tunnel-adapter", &["network.egress-guard"], Some(18080));
    adapter.speaks = vec!["network.egress-guard@1".to_owned()];
    let mut owed = an_installed("tunnelled", vec![a_placed("tunnel", &[], None), adapter]);
    owed.owed = vec![crate::plugin::speaking("tunnel-adapter").proof];
    let paid = an_installed("paid", vec![a_placed("relay", &[], None)]);
    let mut installed = vec![owed, paid];
    let mut services = Vec::new();

    super::super::withholding::held_out(&mut services, &mut installed, &[]);

    let kept: Vec<(&str, Vec<&str>)> = installed
        .iter()
        .map(|one| {
            (
                one.plugin.as_str(),
                one.services
                    .iter()
                    .map(|placed| placed.service.as_str())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        kept,
        vec![("tunnelled", vec!["tunnel"]), ("paid", vec!["relay"])]
    );
}
