use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::{addresses, of, passes, refused, Pass, Unfenced};

#[test]
fn a_fence_is_named_for_its_service_and_handed_every_host_address_comma_separated() {
    assert_eq!(of("flaresolverr"), "flaresolverr-fence");
    assert_eq!(
        addresses(&[
            IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7)),
            IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
        ]),
        "203.0.113.7,2001:db8::1"
    );
    assert_eq!(addresses(&[]), "");
}

#[test]
fn each_reason_a_service_is_left_unfenced_names_it() {
    for (unfenced, said) in [
        (Unfenced::Taken, "named flaresolverr-fence"),
        (Unfenced::Unpinned, "this build's bundle pins none"),
        (
            Unfenced::Unheld,
            "containers were not shown to hold the nftables rules",
        ),
        (Unfenced::Unaddressed, "host are not known"),
        (Unfenced::Unprogrammed, "could not be put in place"),
        (Unfenced::Outdated, "is too old to hold it back"),
        (Unfenced::Unstartable, "did not say how its image starts"),
        (
            Unfenced::Unlooked,
            "whether its image leads what is mounted",
        ),
        (Unfenced::Unread, "could not be read from the engine"),
    ] {
        let why = unfenced.why("flaresolverr");
        assert!(why.starts_with("flaresolverr "), "{why}");
        assert!(why.contains(said), "{why}");
    }
}

#[test]
fn kept_addresses_are_read_whole_or_not_at_all() {
    assert_eq!(
        super::kept("203.0.113.7\n\n2001:db8::1\n"),
        vec![
            IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7)),
            IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
        ]
    );
    assert!(super::kept("203.0.113.7\nnot one\n").is_empty());
    assert!(super::kept("").is_empty());
}

#[test]
fn the_rules_are_held_only_where_the_engine_said_so_and_nothing_else() {
    assert!(super::holds("held\n"));
    assert!(super::holds(super::HOLDS));
    for held in ["", "held held", "not held", "nft refused the ruleset"] {
        assert!(!super::holds(held), "{held:?}");
    }
}

#[test]
fn a_held_group_is_its_digits_alone_and_anything_else_is_none() {
    for (held, group) in [
        ("44", Some(44)),
        (" 44\n", Some(44)),
        ("", None),
        ("+44", None),
        ("-44", None),
        ("render", None),
        ("4294967296", None),
    ] {
        assert_eq!(super::group(held), group, "{held:?}");
    }
}

#[test]
fn a_held_network_reads_whole_with_its_gateway_inside_its_subnet_or_not_at_all() {
    let held = super::answered(
        "own 10.80.0.8/29 10.80.0.9 abc\n\
         outside 10.80.0.16/29 10.80.0.33 def\n\
         unaligned 10.80.0.9/29 10.80.0.10 ghi\n\
         short 10.80.0.24/29 10.80.0.25\n\
         long 10.80.0.24/29 10.80.0.25 jkl more\n",
    );
    assert_eq!(held.keys().collect::<Vec<_>>(), ["own"]);
    let own = held.get("own").cloned();
    assert_eq!(
        own.as_ref().map(|own| own.line("own")),
        Some("own 10.80.0.8/29 10.80.0.9 abc\n".to_owned())
    );
    assert_eq!(
        own.as_ref().map(|own| super::networks([own])),
        Some("10.80.0.8/29=10.80.0.9".to_owned())
    );
    assert_eq!(super::Answered::of("10.80.0.8/29", "10.80.0.9", ""), None);
}

#[test]
fn a_held_network_of_either_family_reads_only_with_a_prefix_its_family_fits() {
    let six = super::Answered::of("fd00:80::/64", "fd00:80::1", "abc");
    assert_eq!(
        six.map(|six| six.line("six")),
        Some("six fd00:80::/64 fd00:80::1 abc\n".to_owned())
    );
    assert_eq!(
        super::Answered::of("10.80.0.8/33", "10.80.0.9", "abc"),
        None
    );
    assert_eq!(
        super::Answered::of("fd00:80::/129", "fd00:80::1", "abc"),
        None
    );
}

#[test]
fn a_service_held_inside_the_stack_is_named_so_where_its_networks_are_unread() {
    let why = Unfenced::Unread.why("dashy");
    assert!(why.starts_with("dashy is held inside the stack"), "{why}");
    assert!(why.contains("subnet and gateway"), "{why}");
}

#[test]
fn each_stand_in_is_let_through_on_its_port_and_carried_where_it_is_answered_apart() {
    assert_eq!(
        passes(&[
            Pass {
                host: "conformance-download".to_owned(),
                port: 8080,
                answered: None,
            },
            Pass {
                host: "api.radarr.video".to_owned(),
                port: 443,
                answered: Some(49200),
            },
        ]),
        "conformance-download:8080,api.radarr.video:443:49200"
    );
    assert_eq!(passes(&[]), "");
}

#[test]
fn a_refusal_names_the_question_or_the_address_and_a_documentation_address_is_none() {
    assert_eq!(
        refused("fence: refused question api.radarr.video\n"),
        Some("api.radarr.video")
    );
    assert_eq!(refused("fence: refused question ."), Some("."));
    assert_eq!(
        refused("fence: refused connection 104.16.1.2 443"),
        Some("104.16.1.2")
    );
    assert_eq!(
        refused("fence: refused connection 2606:4700::1 -"),
        Some("2606:4700::1")
    );
    assert_eq!(refused("fence: refused connection ? 80"), Some("?"));
    for documented in [
        "192.0.2.1 51820",
        "198.51.100.200 443",
        "203.0.113.9 80",
        "2001:db8::5 443",
        "3fff::1 443",
    ] {
        assert_eq!(
            refused(&format!("fence: refused connection {documented}")),
            None,
            "{documented}"
        );
    }
    assert_eq!(refused("fence: holding the namespace"), None);
    assert_eq!(refused("an application line"), None);
}

#[test]
fn an_image_is_in_its_repository_whatever_its_tag_and_digest() {
    for reference in [
        "ghcr.io/lemonfiber/fence",
        "ghcr.io/lemonfiber/fence:0.19.0",
        "ghcr.io/lemonfiber/fence@sha256:9e1d",
        "ghcr.io/lemonfiber/fence:0.19.0@sha256:9e1d",
    ] {
        assert_eq!(
            super::repository(reference),
            "ghcr.io/lemonfiber/fence",
            "{reference}"
        );
    }
    assert_eq!(
        super::repository("localhost:5000/fence"),
        "localhost:5000/fence"
    );
}
