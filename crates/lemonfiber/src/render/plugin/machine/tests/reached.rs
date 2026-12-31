//! How each installed service is said to be reached.

use super::installed::listing;
use super::*;

/// A loopback service says so and names no address: lemonfiber renders one from
/// the tier, and a line here spelling one out would be a second answer.
#[test]
fn an_operator_surface_is_shown_as_this_machine_only_and_still_on_the_panel() {
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: vec![recorded(
            "komga",
            Some(Reached::Loopback {
                port: 9000,
                group: Some("Operators".to_owned()),
            }),
        )],
        install: None,
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(said.contains("this machine only, on port 9000"), "{said}");
    assert!(said.contains("under Operators"), "{said}");
    assert!(
        !said.contains("as komga"),
        "a loopback service was given a name: {said}"
    );
}

/// A proxied service is reached by name through the stack's proxy, and on this machine
/// alone where the stack runs none.
#[test]
fn a_proxied_service_is_shown_by_name_through_the_proxy_or_on_this_machine_alone() {
    let proxied = Reached::Proxied {
        port: 2586,
        hostname: "push".to_owned(),
        group: None,
    };
    let fronted = installs(&listing(vec![recorded("ntfy", Some(proxied.clone()))])).text();
    let alone = installs(&Installs {
        unproxied: true,
        ..listing(vec![recorded("ntfy", Some(proxied))])
    })
    .text();

    assert!(
        fronted.contains(
            "this machine on port 2586, and the household as push through the stack's proxy"
        ),
        "{fronted}"
    );
    assert!(
        alone.contains("this machine only, on port 2586, since the stack runs no proxy"),
        "{alone}"
    );
    assert!(!alone.contains("as push"), "{alone}");
}

#[test]
fn a_service_the_manifest_named_no_group_for_is_shown_without_one() {
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: vec![recorded(
            "komga",
            Some(Reached::Loopback {
                port: 9000,
                group: None,
            }),
        )],
        install: None,
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(said.contains("this machine only, on port 9000"), "{said}");
    assert!(!said.contains("under"), "{said}");
}

/// Nothing of a service declaring egress is published on this machine, so it is reached
/// through the stack's proxy alone, by name, and on the port the proxy publishes for it where
/// its tier is the household's, and by nobody where the stack runs no proxy or its tier names
/// no name.
#[test]
fn a_service_declaring_egress_is_shown_reached_through_the_proxy_alone_or_by_nobody() {
    let egressed = |reached: Reached| {
        let mut one = recorded("seerr", Some(reached));
        for placed in &mut one.services {
            placed.fields.egress = Some(lemonfiber_manifest::container::egressed::Egress {
                hosts: Vec::new(),
                opens: Vec::new(),
                read_at: None,
            });
        }
        one
    };
    let household = Reached::Household {
        port: 5055,
        hostname: "requests".to_owned(),
        group: Some("Library".to_owned()),
    };
    let fronted = installs(&listing(vec![egressed(household.clone())])).text();
    let alone = installs(&Installs {
        unproxied: true,
        ..listing(vec![egressed(household)])
    })
    .text();
    let named = installs(&listing(vec![egressed(Reached::Proxied {
        port: 5055,
        hostname: "requests".to_owned(),
        group: None,
    })]))
    .text();
    let unnamed = installs(&listing(vec![egressed(Reached::Loopback {
        port: 5055,
        group: None,
    })]))
    .text();

    assert!(
        fronted.contains(
            "the household as requests and on port 5055 through the stack's proxy alone, since \
             nothing of a service declaring egress is published on this machine, under Library"
        ),
        "{fronted}"
    );
    assert!(
        alone.contains("nobody, since nothing of a service declaring egress is published on this machine and the stack runs no proxy to reach it by name"),
        "{alone}"
    );
    assert!(
        unnamed.contains("nobody, since nothing of a service declaring egress is published on this machine and it has no name the stack's proxy reaches it by"),
        "{unnamed}"
    );
    assert!(
        named.contains(
            "the household as requests through the stack's proxy alone, since nothing of a \
             service declaring egress is published on this machine"
        ),
        "{named}"
    );
    assert!(!alone.contains("5055"), "{alone}");
    assert!(!named.contains("5055"), "{named}");
}
