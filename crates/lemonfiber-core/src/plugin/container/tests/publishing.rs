use super::super::super::installed::{Placed, Reached};
use super::{HOUSEHOLD, LOOPBACK, document, list, placed};

/// An operator surface is published where the stack publishes its own.
///
/// The address is this build's answer to the tier rather than anything a manifest
/// said: the only thing changed here is the tier.
#[test]
fn each_tier_is_published_on_the_interface_the_tier_decides() {
    assert!(document(placed()).contains(&format!("{HOUSEHOLD}:25690:25690")));

    let operator = document(Placed {
        reached: Some(Reached::Loopback {
            port: 25690,
            group: None,
        }),
        ..placed()
    });
    assert!(
        operator.contains(&format!("{LOOPBACK}:25690:25690")),
        "got: {operator}"
    );
    assert!(!operator.contains(HOUSEHOLD), "got: {operator}");
}

/// A proxied service and every further port it publishes are on this machine's loopback
/// alone: the household reaches it by name through the proxy, never at a port.
#[test]
fn a_proxied_service_publishes_on_loopback_alone() {
    let mut proxied = Placed {
        reached: Some(Reached::Proxied {
            port: 25690,
            hostname: "comics".to_owned(),
            group: None,
        }),
        ..placed()
    };
    proxied.fields.publish = vec![lemonfiber_manifest::container::Publish {
        port: 25601,
        listens: None,
    }];

    let entry = document(proxied);

    assert!(
        entry.contains(&format!("{LOOPBACK}:25690:25690")),
        "got: {entry}"
    );
    assert!(
        entry.contains(&format!("{LOOPBACK}:25601:25601")),
        "got: {entry}"
    );
    assert!(!entry.contains(HOUSEHOLD), "got: {entry}");
}

/// A service with no listener is written with no ports at all.
///
/// Not a port mapping onto nothing, and not an empty list: a service that
/// publishes nothing is a different entry rather than the same one with a blank
/// in it.
#[test]
fn a_service_with_no_listener_publishes_nothing() {
    let entry = document(Placed {
        reached: None,
        ..placed()
    });
    assert!(!entry.contains("ports:"), "got: {entry}");
    assert!(entry.contains("volumes:"), "got: {entry}");
}

/// The port a service speaks its contracts on is published on this machine's loopback
/// alone, at whatever host port the engine gives it; one that speaks nothing publishes
/// the port it listens on no further than the stack's network.
#[test]
fn the_port_an_adapter_speaks_on_is_published_on_loopback_at_a_port_the_engine_picks() {
    let adapter = document(Placed {
        reached: None,
        listens: Some(8080),
        speaks: vec!["media.serve@1".to_owned()],
        fronts: None,
        upstream: std::collections::BTreeMap::new(),
        ..placed()
    });
    assert!(
        adapter.contains(&format!("{LOOPBACK}::8080")),
        "got: {adapter}"
    );
    let silent = document(Placed {
        reached: None,
        listens: Some(8080),
        ..placed()
    });
    assert!(!silent.contains("ports:"), "got: {silent}");
}

/// The port a service's exporter answers on is published on this machine's loopback alone,
/// at whatever host port the engine gives it, so the core on the host scrapes it; a port it
/// shares with the contract port is published once.
#[test]
fn the_port_an_exporter_answers_on_is_published_on_loopback_at_a_port_the_engine_picks() {
    let exporter = |port| lemonfiber_manifest::container::Metrics {
        port,
        path: "/metrics".to_owned(),
        series: vec!["up".to_owned()],
    };
    let mut exporting = Placed {
        reached: None,
        listens: Some(9707),
        ..placed()
    };
    exporting.fields.metrics = Some(exporter(9707));
    let entry = document(exporting);
    assert!(entry.contains(&format!("{LOOPBACK}::9707")), "got: {entry}");
    assert!(!entry.contains(HOUSEHOLD), "got: {entry}");
    let mut speaking = Placed {
        reached: None,
        listens: Some(8080),
        speaks: vec!["media.serve@1".to_owned()],
        fronts: None,
        upstream: std::collections::BTreeMap::new(),
        ..placed()
    };
    speaking.fields.metrics = Some(exporter(8080));
    let entry = document(speaking);
    assert_eq!(
        entry.matches(&format!("{LOOPBACK}::8080")).count(),
        1,
        "got: {entry}"
    );
}

/// A service speaking a contract whose `events` operation tells the core what happened
/// resolves the name containers reach this machine by to the engine's host gateway; one
/// speaking any other contract, or none, resolves nothing extra.
#[test]
fn an_adapter_reaches_this_machine_by_the_name_containers_do() {
    let speaking = |spoken: Vec<String>| {
        document(Placed {
            speaks: spoken,
            listens: Some(8080),
            ..placed()
        })
    };
    for (capability, major) in crate::notify::events::TOLD_OVER {
        for spoken in [
            lemonfiber_contract::spoken(capability, major),
            lemonfiber_contract::spoken_at(capability, major, 11),
        ] {
            let adapter = speaking(vec![spoken]);
            assert_eq!(
                list(&adapter, "kiosk", "extra_hosts"),
                ["host.docker.internal:host-gateway"],
                "got: {adapter}"
            );
        }
    }
    let gate = speaking(vec![lemonfiber_contract::spoken(
        lemonfiber_contract::capabilities::request::gate::CAPABILITY,
        lemonfiber_contract::capabilities::request::gate::MAJOR,
    )]);
    assert!(!gate.contains("extra_hosts"), "got: {gate}");
    assert!(!document(placed()).contains("extra_hosts"));
}

/// A renderer reads the store on this machine, so the service speaking `metrics.render` and the
/// upstream it fronts each resolve the name containers reach this machine by; a sibling neither
/// speaking it nor fronted by one resolves nothing extra.
#[test]
fn a_renderer_and_the_upstream_it_fronts_reach_this_machine_by_the_name_containers_do() {
    use lemonfiber_contract::capabilities::metrics::render;
    let adapter = Placed {
        service: "grafana-adapter".to_owned(),
        speaks: vec![lemonfiber_contract::spoken(
            render::CAPABILITY,
            render::MAJOR,
        )],
        fronts: Some("grafana".to_owned()),
        listens: Some(8080),
        reached: None,
        ..placed()
    };
    let upstream = Placed {
        service: "grafana".to_owned(),
        ..placed()
    };
    let sibling = Placed {
        service: "kiosk".to_owned(),
        ..placed()
    };
    let written = super::written(
        &super::installed(vec![adapter, upstream, sibling]),
        &crate::project::Reading::bare(),
    );
    for service in ["grafana-adapter", "grafana"] {
        assert_eq!(
            list(&written, service, "extra_hosts"),
            ["host.docker.internal:host-gateway"],
            "{service}: {written}"
        );
    }
    assert!(
        list(&written, "kiosk", "extra_hosts").is_empty(),
        "got: {written}"
    );
}
