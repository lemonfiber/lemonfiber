use super::{
    address, publishes_a_name, reached_at, reaches_the_household, Address, Place, MAY_CHANGE,
};
use crate::platform::Environment;

#[test]
fn a_name_is_preferred_over_the_address_somebody_wrote_down() {
    assert_eq!(
        address(
            Some("kitchen-nas"),
            Some("192.168.1.10"),
            Environment::MacOs,
            5055
        ),
        Some(Address {
            url: "http://kitchen-nas.local:5055".to_owned(),
            caution: None,
        })
    );
}

/// The router's domain is dropped, because the responder is what answers.
///
/// A machine reports itself with whatever suffix came with the lease, and a
/// router that hands out a domain does not necessarily answer for it. Measured
/// against a common home router: `machine.fritz.box` does not resolve at all,
/// while `machine.local` answers — so keeping the domain publishes an address
/// that opens nothing, and does it without looking wrong.
#[test]
fn the_domain_a_router_handed_out_is_dropped_for_the_one_that_answers() {
    assert_eq!(
        address(Some("nas.lan"), None, Environment::Windows, 8096).map(|url| url.url),
        Some("http://nas.local:8096".to_owned())
    );
    assert_eq!(
        address(
            Some("kitchen-nas.fritz.box"),
            None,
            Environment::MacOs,
            5055
        )
        .map(|url| url.url),
        Some("http://kitchen-nas.local:5055".to_owned())
    );
}

/// A name already in the form the responder answers to is left alone.
///
/// Some machines report themselves that way. Appending a second `.local` would
/// ask for a machine nobody has.
#[test]
fn a_name_already_in_the_responders_form_gains_no_second_suffix() {
    assert_eq!(
        address(Some("nas.local"), None, Environment::MacOs, 8096).map(|url| url.url),
        Some("http://nas.local:8096".to_owned())
    );
}

#[test]
fn a_machine_with_no_responder_is_not_offered_by_a_name_that_resolves_nowhere() {
    // A name that fails does not look wrong, which is what makes it worse than
    // a number that says it may change.
    assert!(!publishes_a_name(Environment::LinuxNative));
    assert!(!publishes_a_name(Environment::LinuxDesktop));
    assert!(!publishes_a_name(Environment::Unsupported));
    assert!(publishes_a_name(Environment::MacOs));
    assert!(publishes_a_name(Environment::Windows));
}

#[test]
fn a_number_is_given_with_the_note_that_it_may_change() {
    assert_eq!(
        address(
            Some("kitchen-nas"),
            Some("192.168.1.10"),
            Environment::LinuxNative,
            5055
        ),
        Some(Address {
            url: "http://192.168.1.10:5055".to_owned(),
            caution: Some(MAY_CHANGE.to_owned()),
        })
    );
}

#[test]
fn a_name_the_operator_wrote_down_is_taken_at_its_word() {
    // Their network resolves it, which this cannot check and should not overrule.
    assert_eq!(
        address(None, Some("nas.home.arpa"), Environment::LinuxNative, 5055),
        Some(Address {
            url: "http://nas.home.arpa:5055".to_owned(),
            caution: None,
        })
    );
}

#[test]
fn the_address_this_stack_ships_with_reaches_nobody_and_is_not_offered() {
    // What it ships with means this machine and nowhere else, which is right for
    // a machine nobody has told where it is and wrong to hand anybody.
    assert!(!reaches_the_household("localhost"));
    assert!(!reaches_the_household("LOCALHOST"));
    assert!(!reaches_the_household("127.0.0.1"));
    assert!(!reaches_the_household("::1"));
    assert!(!reaches_the_household("   "));
    assert!(reaches_the_household("192.168.1.10"));
    assert!(reaches_the_household("nas.home.arpa"));
}

#[test]
fn an_address_published_on_every_interface_names_none_of_them() {
    // What the stack's own binding setting defaults to says which interfaces a
    // service is published on, and nothing at all about where to reach it.
    let every = std::net::Ipv4Addr::UNSPECIFIED.to_string();
    assert!(!reaches_the_household(&every));
    assert_eq!(
        address(None, Some(&every), Environment::LinuxNative, 5055),
        None
    );
}

#[test]
fn a_machine_that_says_nothing_and_a_file_that_says_nothing_give_no_address() {
    // Rather than one built from a default, which is an address somebody sends
    // on and nobody can reach.
    assert_eq!(address(None, None, Environment::MacOs, 5055), None);
    assert_eq!(address(Some("  "), None, Environment::MacOs, 5055), None);
    assert_eq!(
        address(Some("kitchen-nas"), None, Environment::LinuxNative, 5055),
        None
    );
}

/// A service the proxy publishes is handed over at its label in front of the configured
/// domain, over the certificates the proxy obtains for it; with no domain, a blank one,
/// or one kept for examples and tests, there is no address rather than a guess.
#[test]
fn a_proxied_service_is_reached_at_its_label_in_front_of_a_real_domain() {
    use super::proxied;

    assert_eq!(
        proxied("ask", Some(" home.lan. ")).map(|address| address.url),
        Some("https://ask.home.lan".to_owned())
    );
    assert!(proxied("ask", Some("home.lan")).is_some_and(|address| address.caution.is_none()));
    for unresolved in [
        None,
        Some(""),
        Some("home.example"),
        Some("box.TEST"),
        Some("localhost"),
    ] {
        assert_eq!(proxied("ask", unresolved), None, "{unresolved:?}");
    }
}

/// A service the proxy alone publishes is handed over by its name where a real domain is
/// configured, and otherwise at this machine on the port the proxy publishes for it, the
/// same address any service this machine publishes is handed over at; with neither a
/// domain nor that port, there is none.
#[test]
fn a_service_through_the_proxy_is_reached_by_name_else_at_the_proxy_port() {
    use super::{through_proxy, Place};

    let place = |domain| Place {
        named: Some("kitchen-nas"),
        recorded: None,
        domain,
        environment: Environment::MacOs,
    };
    assert_eq!(
        through_proxy("requests", Some(5055), &place(Some("home.lan"))).map(|one| one.url),
        Some("https://requests.home.lan".to_owned())
    );
    for domain in [None, Some("home.example")] {
        assert_eq!(
            through_proxy("requests", Some(5055), &place(domain)).map(|one| one.url),
            Some("http://kitchen-nas.local:5055".to_owned()),
            "{domain:?}"
        );
        assert_eq!(through_proxy("requests", None, &place(domain)), None);
    }
}

#[test]
fn an_ipv6_address_is_handed_out_in_brackets() {
    assert_eq!(
        address(None, Some("2001:db8::7"), Environment::LinuxNative, 8096),
        Some(Address {
            url: "http://[2001:db8::7]:8096".to_owned(),
            caution: Some(MAY_CHANGE.to_owned()),
        })
    );
}

/// This machine, called `named`, on `environment`, with everything recorded.
const fn place(named: Option<&str>, environment: Environment) -> Place<'_> {
    Place {
        named,
        recorded: Some("192.0.2.7"),
        domain: Some("home.arpa"),
        environment,
    }
}

#[test]
fn a_service_is_reached_at_every_address_the_household_is_handed() {
    assert_eq!(
        reached_at(
            Some("home"),
            3000,
            &place(Some("my-mac"), Environment::MacOs)
        ),
        [
            "localhost:3000",
            "my-mac.local:3000",
            "192.0.2.7:3000",
            "home.home.arpa"
        ]
    );
}

#[test]
fn a_machine_not_handed_out_by_its_name_is_not_reached_at_it() {
    let reached = reached_at(None, 3000, &place(Some("nas"), Environment::LinuxNative));

    assert!(!reached.iter().any(|one| one.contains("nas")));
    assert!(reached.contains(&"192.0.2.7:3000".to_owned()));
}

#[test]
fn nothing_recorded_leaves_this_machine_alone() {
    let nothing = Place {
        named: None,
        recorded: Some("localhost"),
        domain: Some("home.example"),
        environment: Environment::LinuxNative,
    };
    assert_eq!(reached_at(Some("home"), 3000, &nothing), ["localhost:3000"]);
}
