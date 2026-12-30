use lemonfiber_contract::capabilities::proxy::front;

#[test]
fn a_speaker_answers_its_contracts_on_its_own_port_for_its_own_upstream_or_the_one_it_fronts() {
    let mut adapter = crate::test_support::a_placed("series", &["library.curate"], Some(8080));
    let upstream = crate::test_support::a_placed("series-upstream", &[], Some(8989));
    assert_eq!(adapter.contract_port(), None, "it speaks nothing");
    adapter.speaks = vec!["library.curate@1".to_owned()];
    assert_eq!(adapter.contract_port(), Some(8080));
    adapter.contract = Some(8081);
    assert_eq!(adapter.contract_port(), Some(8081));
    let curator = crate::test_support::an_installed("series", vec![adapter.clone(), upstream]);
    assert_eq!(
        curator
            .upstream_of(&adapter)
            .map(|one| one.service.as_str()),
        Some("series")
    );
    adapter.fronts = Some("series-upstream".to_owned());
    assert_eq!(
        curator
            .upstream_of(&adapter)
            .map(|one| one.service.as_str()),
        Some("series-upstream")
    );
}

/// A proxy's own service answers on this machine only where a domain is recorded, since the
/// project publishes none of its own ports without one; the rest of its plugin answers
/// either way.
#[test]
fn a_proxy_answers_at_its_own_port_only_under_a_recorded_domain() {
    let proxy = crate::test_support::a_placed("caddy", &[], Some(80));
    let mut adapter =
        crate::test_support::a_placed("caddy-adapter", &[front::CAPABILITY], Some(8080));
    adapter.fronts = Some("caddy".to_owned());
    let installed = [crate::test_support::an_installed(
        "caddy",
        vec![proxy, adapter],
    )];
    assert_eq!(
        installed[0].proxy().map(|one| one.service.as_str()),
        Some("caddy")
    );
    let named = crate::plugin::answering(&installed, true, &std::collections::BTreeSet::new());
    assert_eq!(
        named.get("caddy").map(String::as_str),
        Some("http://127.0.0.1:80")
    );
    let unnamed = crate::plugin::answering(&installed, false, &std::collections::BTreeSet::new());
    assert_eq!(unnamed.get("caddy"), None);
    assert_eq!(
        unnamed.get("caddy-adapter").map(String::as_str),
        Some("http://127.0.0.1:8080")
    );
}

/// A plugin bringing no proxy answers at every port it publishes, a domain recorded or not.
#[test]
fn a_plugin_bringing_no_proxy_answers_alike_without_a_domain() {
    let installed = [crate::test_support::an_installed(
        "series",
        vec![crate::test_support::a_placed(
            "series",
            &["library.curate"],
            Some(8989),
        )],
    )];
    assert_eq!(installed[0].proxy(), None);
    assert_eq!(
        crate::plugin::answering(&installed, false, &std::collections::BTreeSet::new(),),
        crate::plugin::answering(&installed, true, &std::collections::BTreeSet::new(),)
    );
    assert_eq!(
        crate::plugin::answering(&installed, false, &std::collections::BTreeSet::new(),).len(),
        1
    );
}
