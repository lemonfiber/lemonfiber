use super::units;

#[test]
fn a_service_nothing_fills_is_waited_on_alone() {
    let ctx = crate::test_support::a_context().build();
    let Ok(manifest) = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK) else {
        unreachable!("the bundled stack reads")
    };
    let started = ["no-such-service".to_owned()];

    let grouped = units(&ctx, &manifest, &started);

    assert_eq!(grouped, vec![vec!["no-such-service".to_owned()]]);
}
