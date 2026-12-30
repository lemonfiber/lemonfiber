use super::super::leak::Reach;
use super::super::Verdict;
use super::{
    held_from, marked, not_asked_for, not_attempted, proven, put_addresses, put_routes,
    read_addresses, read_link, read_route, read_routes, set_link, tunnel_device, verdict, Held,
};

#[test]
fn the_device_is_read_from_the_route_rather_than_assumed() {
    // OpenVPN and WireGuard name it differently and a fork could name it
    // anything; what they share is that traffic to the internet leaves by it.
    assert_eq!(
        tunnel_device("192.0.2.1 dev tun0 table 51820 src 10.64.0.2 uid 0 \n    cache ").as_deref(),
        Some("tun0")
    );
    assert_eq!(
        tunnel_device("default dev wg0 scope link").as_deref(),
        Some("wg0")
    );
}

#[test]
fn a_route_naming_no_device_yields_none_rather_than_a_guess() {
    assert_eq!(tunnel_device(""), None);
    assert_eq!(tunnel_device("default via 10.8.0.1"), None);
    assert_eq!(tunnel_device("dev"), None, "the word with nothing after it");
}

/// The routes Gluetun's network holds, as `ip` lists them: the machine's own way out is the
/// default one, and the tunnel's is in a table of its own.
const GLUETUNS: &str = "default dev tun0 table 51820 \n\
     unreachable default table 51820 scope nowhere metric 2147483647 \n\
     default via 172.18.0.1 dev eth0 table 200 \n\
     default via 172.18.0.1 dev eth0 \n\
     172.18.0.0/16 dev eth0 proto kernel scope link src 172.18.0.2 \n\
     local 10.64.0.2 dev tun0 table local proto kernel scope host src 10.64.0.2 \n";

#[test]
fn only_what_goes_with_the_tunnel_is_put_back_and_in_the_table_it_stood_in() {
    let joined = |every: Vec<Vec<String>>| -> Vec<String> {
        every.iter().map(|words| words.join(" ")).collect()
    };
    assert_eq!(
        joined(put_routes("-4", GLUETUNS, "tun0")),
        ["ip -4 route replace default dev tun0 table 51820"]
    );
    assert_eq!(
        joined(put_routes("-4", "default dev wg0 scope link \n", "wg0")),
        ["ip -4 route replace default dev wg0 scope link"]
    );
    assert!(put_routes("-4", GLUETUNS, "wg0").is_empty());

    let listed = "3: wg0: <POINTOPOINT,NOARP,UP> mtu 1420\n    \
                  inet6 fd00::2/128 scope global \n       valid_lft forever\n    \
                  inet6 fe80::1/64 scope link \n";
    assert_eq!(
        joined(put_addresses(listed, "wg0")),
        ["ip -6 address replace fd00::2/128 dev wg0"]
    );
}

#[test]
fn the_commands_read_and_move_the_link() {
    assert_eq!(read_route().join(" "), "ip route get 192.0.2.1");
    assert_eq!(read_link("tun0").join(" "), "ip link show dev tun0");
    assert_eq!(read_routes("-6").join(" "), "ip -6 route show table all");
    assert_eq!(
        read_addresses("wg0").join(" "),
        "ip -6 address show dev wg0"
    );
    assert_eq!(
        set_link("tun0", false).last().map(String::as_str),
        Some("down")
    );
    assert_eq!(
        set_link("tun0", true).last().map(String::as_str),
        Some("up")
    );
    assert!(set_link("wg0", true).contains(&"wg0".to_owned()));
}

#[test]
fn a_tunnels_own_device_and_one_that_is_up_are_told_by_their_marks() {
    let up = "3: tun0: <POINTOPOINT,NOARP,UP,LOWER_UP> mtu 1320 qdisc noqueue";
    let down = "4: wg0: <POINTOPOINT,NOARP> mtu 1420 qdisc noqueue state DOWN";
    let machines = "2: eth0@if8: <BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500";
    assert!(marked(up, super::TUNNELS_OWN) && marked(up, super::IS_UP));
    assert!(marked(down, super::TUNNELS_OWN) && !marked(down, super::IS_UP));
    assert!(!marked(machines, super::TUNNELS_OWN));
    assert!(!marked("", super::IS_UP), "a device that is not there");
}

#[test]
fn traffic_that_stops_proves_nothing_unless_the_tunnel_was_seen_to_be_away() {
    let before = Reach::Address("185.65.1.1".to_owned());
    let elsewhere = Reach::Address("203.0.113.7".to_owned());
    assert_eq!(proven(&Reach::Blocked, &before, true), Held::Yes);
    for reached in [&Reach::Blocked, &Reach::Down, &before] {
        let held = proven(reached, &before, false);
        assert!(matches!(held, Held::NotAttempted { .. }), "{held:?}");
    }
    for gone in [true, false] {
        let held = proven(&elsewhere, &before, gone);
        assert!(matches!(held, Held::No { .. }), "{held:?}");
    }
}

/// A verdict as it reads, so a test can assert on its kind and its contents
/// without a `match` carrying arms this check never produces — and without a
/// `matches!` inside an `assert!`, whose failing branch nothing ever takes.
fn shown(said: &Verdict) -> String {
    format!("{said:?}")
}

#[test]
fn traffic_that_leaves_while_the_tunnel_is_down_is_the_leak_this_exists_to_find() {
    let leaked = held_from(&Reach::Address("203.0.113.7".to_owned()));
    assert_eq!(
        leaked,
        Held::No {
            seen: "203.0.113.7".to_owned()
        }
    );
    // And it is a failure, with the address the world saw attached — that
    // being the operator's own is the whole point.
    let said = shown(&verdict(&leaked));
    assert!(said.starts_with("Fail"), "{said}");
    assert!(
        said.contains("203.0.113.7"),
        "the address the world saw: {said}"
    );
}

#[test]
fn traffic_that_stops_is_the_guarantee_proven_rather_than_assumed() {
    assert_eq!(held_from(&Reach::Blocked), Held::Yes);
    assert_eq!(held_from(&Reach::Down), Held::Yes);
    assert!(shown(&verdict(&Held::Yes)).starts_with("Pass"));
}

#[test]
fn a_client_that_answered_unreadably_is_not_a_killswitch_that_held() {
    // The dangerous half of two states that are easy to read as one. "wget
    // could not transfer" is `Blocked`; "wget transferred and the body is not an
    // address" is a completed round trip to a public host while the tunnel was
    // down, and reading it as `Blocked` would report the guarantee proven.
    //
    // A captive portal, an ISP interception page, an echo answering JSON, and
    // any 4xx or 5xx from a server that did answer all produce it.
    let unreadable = held_from(&Reach::Unreadable);
    assert_ne!(
        unreadable,
        Held::Yes,
        "the client reached something, which is the opposite of traffic stopping"
    );
    let said = shown(&verdict(&unreadable));
    assert!(said.starts_with("Unverified"), "{said}");
    assert!(
        !said.starts_with("Pass"),
        "nothing about this proves the killswitch: {said}"
    );
}

#[test]
fn a_probe_that_could_not_run_accuses_nobody() {
    // Saying a stack leaks on the strength of a failed command would be a
    // fault report about the checker.
    let unknown = held_from(&Reach::Unknown);
    assert!(
        unknown != Held::Yes,
        "a failed probe is not a proven killswitch"
    );
    assert!(shown(&verdict(&unknown)).starts_with("Unverified"));
}

#[test]
fn a_tunnel_that_did_not_come_back_is_reported_as_the_fault_it_is() {
    // This check breaks something on purpose. Failing to put it back is not a
    // footnote — the operator is now without a tunnel and does not know it.
    let said = shown(&verdict(&Held::NotRestored {
        gateway: "gluetun".to_owned(),
    }));
    assert!(said.starts_with("Fail"), "{said}");
    assert!(said.contains("did not come back"), "{said}");
    assert!(said.contains("lemonfiber restart gluetun"), "{said}");
}

/// What it disturbs and for how long, both stated before anything is dropped.
///
/// The length is read from the budget that enforces it, so a check given longer
/// cannot go on promising the shorter answer.
#[test]
fn what_it_disturbs_is_said_with_how_long_it_disturbs_it_for() {
    let said = not_asked_for();
    assert!(
        said.contains("dropping the tunnel") && said.contains("interrupts transfers"),
        "it should say what it disturbs: {said}"
    );
    assert!(
        said.contains(&format!(
            "no longer than the {} seconds",
            super::DISTURBANCE.as_secs()
        )),
        "it should say how long for, in the seconds it is bounded to: {said}"
    );
}

#[test]
fn an_untested_killswitch_is_never_reported_as_working() {
    // The comfortable falsehood this feature exists to eliminate.
    let untested = Held::NotAttempted {
        reason: not_asked_for(),
    };
    let finding = super::judged(&untested);
    let said = shown(&finding.verdict);
    assert!(said.starts_with("Unverified"), "{said}");
    // And it says how to get a real answer, which the other unattempted
    // reasons cannot — they are about a stack that is not ready to be tested.
    assert!(
        said.contains("lemonfiber doctor --only vpn --disruptive"),
        "{said}"
    );
    let disruptive = finding
        .disruptive
        .clone()
        .unwrap_or_else(|| unreachable!("{finding:?}"));
    assert_eq!(disruptive.bounded, Some(super::DISTURBANCE.as_secs()));
    assert!(
        disruptive.disturbs.contains("transfer"),
        "{}",
        disruptive.disturbs
    );
    assert!(crate::doctor::narrowing::Narrowing::parse(&disruptive.only)
        .is_some_and(|only| only.keeps(&finding)));
}

#[test]
fn a_killswitch_that_could_not_be_tested_carries_nothing_to_disturb() {
    let finding = super::judged(&not_attempted(true, "the tunnel container is not running"));
    assert_eq!(finding.disruptive, None);
    assert!(matches!(finding.verdict, Verdict::Unverified { .. }));
}

#[test]
fn a_reason_the_test_could_not_run_is_only_given_where_it_was_asked_for() {
    // Without the flag the operator gets the standing "you have not asked",
    // not a complaint about a stack nobody tried to test.
    let asked = not_attempted(true, "the tunnel container is not running");
    assert_eq!(
        asked,
        Held::NotAttempted {
            reason: "the tunnel container is not running".to_owned()
        }
    );
    assert_eq!(
        not_attempted(false, "the tunnel container is not running"),
        Held::NotAttempted {
            reason: not_asked_for()
        }
    );
}
