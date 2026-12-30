//! The VPN leak check, driven through its public surface.
//!
//! The check is built on an `#[async_trait]` engine, and async-trait code tested
//! from a `#[cfg(test)]` module in the same file produces phantom coverage from
//! being compiled twice. So — as with the engine adapter — it is exercised from
//! here instead, through the port, where the fake and the test bodies are not
//! themselves counted and the production code is covered once.

use common::tunnel::*;

use crate::common;
use lemonfiber_core::config::{PortForward, Protocols, Supported};
use lemonfiber_core::doctor::vpn::{Guard, Up, CLIENT_ISOLATED, TUNNEL_UP};
use lemonfiber_core::doctor::{Category, Check, Verdict};
use lemonfiber_core::error::codes::vpn::VPN_CONTAINER_DOWN;
use lemonfiber_core::error::codes::vpn::{LEAKING, TUNNEL_DOWN};
use lemonfiber_core::error::Severity;

#[tokio::test]
async fn matching_addresses_are_a_verified_tunnel() {
    let mut gluetun = Behavior::up("gluetun", Some("185.65.1.1"));
    gluetun.country = Some("nl");
    let subject = check(vec![
        gluetun,
        Behavior::up("qbittorrent", Some("185.65.1.1")),
    ]);
    assert_eq!(subject.category(), Category::Vpn);
    let findings = subject.run().await;

    let note = pass_note(&findings, "vpn.tunnel");
    assert!(
        note.as_deref()
            .is_some_and(|note| note.contains("185.65.1.1") && note.contains("NL")),
        "tunnel note should carry the address and exit country: {note:?}"
    );
    assert!(matches!(
        verdict(&findings, "vpn.egress-match"),
        Some(Verdict::Pass { .. })
    ));
    assert!(matches!(
        verdict(&findings, "vpn.killswitch"),
        Some(Verdict::Unverified { .. })
    ));
}

#[tokio::test]
async fn a_matching_ipv6_address_is_also_verified() {
    // Exercises the address check against a colon-bearing address.
    let findings = check(vec![
        Behavior::up("gluetun", Some("2a02:1234:abcd::1")),
        Behavior::up("qbittorrent", Some("2a02:1234:abcd::1")),
    ])
    .run()
    .await;
    assert!(matches!(
        verdict(&findings, "vpn.egress-match"),
        Some(Verdict::Pass { .. })
    ));
}

#[tokio::test]
async fn a_differing_address_is_a_critical_leak() {
    let findings = check(vec![
        Behavior::up("gluetun", Some("185.65.1.1")),
        Behavior::up("qbittorrent", Some("81.2.3.4")),
    ])
    .run()
    .await;
    assert_eq!(
        problem(&findings, "vpn.egress-match").map(|problem| problem.code),
        Some(LEAKING)
    );
    assert_eq!(
        problem(&findings, "vpn.egress-match").map(|problem| problem.severity),
        Some(Severity::Critical)
    );
    // The tunnel still passed, so the note carries the address without a country
    // the endpoint was not asked for.
    assert!(matches!(
        verdict(&findings, "vpn.tunnel"),
        Some(Verdict::Pass { note: Some(_) })
    ));
}

#[tokio::test]
async fn a_client_online_while_the_tunnel_is_not_is_a_leak() {
    let findings = check(vec![
        Behavior::up("gluetun", None),
        Behavior::up("qbittorrent", Some("81.2.3.4")),
    ])
    .run()
    .await;
    assert_eq!(
        problem(&findings, "vpn.egress-match").map(|problem| problem.code),
        Some(LEAKING)
    );
    assert!(matches!(
        verdict(&findings, "vpn.tunnel"),
        Some(Verdict::Unverified { .. })
    ));
}

#[tokio::test]
async fn a_tunnel_that_cannot_be_asked_is_unverified_not_a_leak() {
    // The client returned an address, but the tunnel's own could not be read at
    // all. Unknown is not proven-absent, so egress cannot be compared and no
    // leak is claimed — the honest answer is unverified, never a critical alarm.
    let mut gluetun = Behavior::up("gluetun", None);
    gluetun.exec_fails = true;
    let findings = check(vec![gluetun, Behavior::up("qbittorrent", Some("81.2.3.4"))])
        .run()
        .await;
    assert!(
        unverified_reason(&findings, "vpn.egress-match")
            .is_some_and(|reason| reason.contains("could not be compared")),
        "an unaskable tunnel makes egress unverified, not a leak"
    );
}

#[tokio::test]
async fn a_contained_client_with_no_connectivity_is_a_warning() {
    let findings = check(vec![
        Behavior::up("gluetun", Some("185.65.1.1")),
        Behavior::up("qbittorrent", None),
    ])
    .run()
    .await;
    assert_eq!(
        problem(&findings, "vpn.egress-match").map(|problem| problem.code),
        Some(CLIENT_ISOLATED)
    );
}

/// What a captive portal answers: a page, with a zero exit status.
const A_PAGE_RATHER_THAN_AN_ADDRESS: &str = "<html>Sign in to continue</html>";

#[tokio::test]
async fn a_client_that_reached_a_portal_is_not_a_client_with_no_connectivity() {
    // The transfer succeeded, so something left the container and a public host answered
    // it. Read as no connectivity, this would be the isolated warning, whose text says
    // "Nothing is leaking" about a client that has just proven it can reach the internet.
    let findings = check(vec![
        Behavior::up("gluetun", Some("185.65.1.1")),
        Behavior::up("qbittorrent", Some(A_PAGE_RATHER_THAN_AN_ADDRESS)),
    ])
    .run()
    .await;
    assert_ne!(
        problem(&findings, "vpn.egress-match").map(|problem| problem.code),
        Some(CLIENT_ISOLATED),
        "an answer from outside the container is not an absence of connectivity"
    );
    assert!(
        matches!(
            verdict(&findings, "vpn.egress-match"),
            Some(Verdict::Unverified { .. })
        ),
        "where its traffic went was not established: {:?}",
        verdict(&findings, "vpn.egress-match")
    );
}

#[tokio::test]
async fn a_tunnel_that_answered_unreadably_is_not_proof_the_client_leaked() {
    // The other direction of the same conflation. The gateway reached something
    // and the answer is not an address, so its own address is unknown rather
    // than proven absent — and a critical leak cannot be claimed against a
    // client that is behaving on the strength of it.
    let findings = check(vec![
        Behavior::up("gluetun", Some(A_PAGE_RATHER_THAN_AN_ADDRESS)),
        Behavior::up("qbittorrent", Some("81.2.3.4")),
    ])
    .run()
    .await;
    assert_ne!(
        problem(&findings, "vpn.egress-match").map(|problem| problem.code),
        Some(LEAKING),
        "an unreadable tunnel is not evidence the client went around it"
    );
    assert!(matches!(
        verdict(&findings, "vpn.egress-match"),
        Some(Verdict::Unverified { .. })
    ));
}

#[tokio::test]
async fn both_unreachable_cannot_confirm_safety() {
    let findings = check(vec![
        Behavior::up("gluetun", None),
        Behavior::up("qbittorrent", None),
    ])
    .run()
    .await;
    assert!(matches!(
        verdict(&findings, "vpn.tunnel"),
        Some(Verdict::Unverified { .. })
    ));
    assert!(matches!(
        verdict(&findings, "vpn.egress-match"),
        Some(Verdict::Unverified { .. })
    ));
}

#[tokio::test]
async fn a_stopped_vpn_container_is_a_definite_fault() {
    let mut gluetun = Behavior::up("gluetun", None);
    gluetun.running = false;
    let mut torrent_client = Behavior::up("qbittorrent", None);
    torrent_client.running = false;
    let findings = check(vec![gluetun, torrent_client]).run().await;
    assert_eq!(
        problem(&findings, "vpn.tunnel").map(|problem| problem.code),
        Some(VPN_CONTAINER_DOWN)
    );
    assert!(matches!(
        verdict(&findings, "vpn.egress-match"),
        Some(Verdict::Skipped { .. })
    ));
}

#[tokio::test]
async fn a_missing_vpn_container_is_a_definite_fault() {
    // The client is up and reaching the internet with no tunnel container at
    // all — the tunnel is definitely down, and the client is leaking.
    let findings = check(vec![Behavior::up("qbittorrent", Some("81.2.3.4"))])
        .run()
        .await;
    assert_eq!(
        problem(&findings, "vpn.tunnel").map(|problem| problem.code),
        Some(VPN_CONTAINER_DOWN)
    );
    assert_eq!(
        problem(&findings, "vpn.egress-match").map(|problem| problem.code),
        Some(LEAKING)
    );
}

#[tokio::test]
async fn a_client_that_cannot_be_asked_is_unverified() {
    let mut torrent_client = Behavior::up("qbittorrent", Some("185.65.1.1"));
    torrent_client.exec_fails = true;
    let findings = check(vec![
        Behavior::up("gluetun", Some("185.65.1.1")),
        torrent_client,
    ])
    .run()
    .await;
    assert!(matches!(
        verdict(&findings, "vpn.egress-match"),
        Some(Verdict::Unverified { .. })
    ));
}

#[tokio::test]
async fn a_gateway_that_cannot_be_asked_is_unverified() {
    let mut gluetun = Behavior::up("gluetun", Some("185.65.1.1"));
    gluetun.exec_fails = true;
    let findings = check(vec![gluetun, Behavior::up("qbittorrent", None)])
        .run()
        .await;
    assert!(matches!(
        verdict(&findings, "vpn.tunnel"),
        Some(Verdict::Unverified { .. })
    ));
}

#[tokio::test]
async fn a_garbage_response_is_not_taken_for_an_address() {
    // A status-zero body that is not an address is no clean answer, so it is
    // treated as no address rather than compared.
    let findings = check(vec![
        Behavior::up("gluetun", Some("not-an-address")),
        Behavior::up("qbittorrent", Some("not-an-address")),
    ])
    .run()
    .await;
    assert!(matches!(
        verdict(&findings, "vpn.tunnel"),
        Some(Verdict::Unverified { .. })
    ));
}

#[tokio::test]
async fn an_unreachable_engine_leaves_the_checks_unverified() {
    let mut engine = Fake::new(vec![]);
    engine.reachable = false;
    let subject = asking(engine).check();
    let findings = subject.run().await;
    assert!(matches!(
        verdict(&findings, "vpn.tunnel"),
        Some(Verdict::Unverified { .. })
    ));
    assert!(matches!(
        verdict(&findings, "vpn.egress-match"),
        Some(Verdict::Unverified { .. })
    ));
}

#[tokio::test]
async fn a_stopped_stack_skips_rather_than_fails() {
    let findings = check(vec![]).run().await;
    assert!(matches!(
        verdict(&findings, "vpn"),
        Some(Verdict::Skipped { .. })
    ));
}

#[tokio::test]
async fn no_torrents_configured_does_not_apply() {
    let subject = asking(Fake::new(vec![])).over(Protocols::none()).check();
    assert!(matches!(
        verdict(&subject.run().await, "vpn"),
        Some(Verdict::Skipped { .. })
    ));
}

#[tokio::test]
async fn leak_detection_switched_off_does_not_apply() {
    // A running stack, so this exercises the echo-off branch itself rather than
    // the stack-not-running one: with leak detection off the egress comparison is
    // skipped rather than run.
    let subject = asking(Fake::new(vec![
        Behavior::up("gluetun", Some("185.65.1.1")),
        Behavior::up("qbittorrent", Some("185.65.1.1")),
    ]))
    .without_leak_detection()
    .check();
    assert!(matches!(
        verdict(&subject.run().await, "vpn"),
        Some(Verdict::Skipped { .. })
    ));
}

#[tokio::test]
async fn leak_detection_off_holds_even_when_the_engine_is_down() {
    // The opt-out is the operator's, and it stands whether or not the engine can
    // be reached: egress stays skipped, never an engine-unreachable unverified.
    let mut engine = Fake::new(vec![]);
    engine.reachable = false;
    let subject = asking(engine).without_leak_detection().check();
    let findings = subject.run().await;
    // The egress group is skipped, not reported unverified against a down engine.
    assert!(matches!(
        verdict(&findings, "vpn"),
        Some(Verdict::Skipped { .. })
    ));
    assert!(
        verdict(&findings, "vpn.egress-match").is_none(),
        "leak detection is off, so no egress finding is produced at all"
    );
}

#[tokio::test]
async fn a_stack_with_no_gateway_does_not_apply() {
    let subject = asking(Fake::new(vec![])).against(empty()).check();
    assert!(matches!(
        verdict(&subject.run().await, "vpn"),
        Some(Verdict::Skipped { .. })
    ));
}

#[tokio::test]
async fn torrents_chosen_without_a_vpn_report_it_not_configured_and_check_no_tunnel() {
    let subject = asking(Fake::new(vec![
        Behavior::up("gluetun", Some("185.65.1.1")),
        Behavior::up("qbittorrent", Some("203.0.113.9")),
    ]))
    .over(Supported {
        protocols: Protocols::both(),
        vpn_declined: true,
    })
    .forwarding(PortForward {
        enabled: true,
        provider: Some("protonvpn".to_owned()),
    })
    .disruptive()
    .check();
    for _ in 0..2 {
        let findings = subject.run().await;
        let checks: Vec<&str> = findings.iter().map(|one| one.check.as_str()).collect();
        assert_eq!(checks, ["vpn"]);
        assert!(matches!(
            verdict(&findings, "vpn"),
            Some(Verdict::Skipped { reason }) if reason.contains("no VPN is configured")
        ));
    }
}

/// The guard holding the stack's tunnel, as the stack names it.
fn gluetun() -> Guard {
    Guard {
        id: "gluetun".to_owned(),
        name: "Gluetun".to_owned(),
    }
}

/// What the check says where the guard could not be asked, with nothing after it.
const UNASKED: &str = "the egress guard could not be asked whether its tunnel is up: ";

#[tokio::test]
async fn a_guard_reporting_its_tunnel_down_is_the_whole_report_and_no_address_is_compared() {
    let mut unreachable = Fake::new(contained());
    unreachable.reachable = false;
    for engine in [Fake::new(contained()), unreachable] {
        let findings = asking(engine)
            .up(Up::Down(gluetun()))
            .disruptive()
            .check()
            .run()
            .await;
        assert_eq!(findings.len(), 1, "{findings:?}");
        let down = failure(&findings, TUNNEL_UP);
        assert_eq!(
            down.as_ref().map(|problem| problem.summary.as_str()),
            Some("Gluetun reports its tunnel down")
        );
        assert_eq!(
            down.as_ref().map(|problem| problem.code.as_str()),
            Some(TUNNEL_DOWN.as_str())
        );
        assert_eq!(
            finding(&findings, TUNNEL_UP).and_then(|one| one.service.as_deref()),
            Some("gluetun")
        );
    }
}

#[tokio::test]
async fn a_guard_reporting_its_tunnel_up_adds_nothing_to_the_comparison() {
    let said = asking(Fake::new(contained())).check().run().await;
    assert!(finding(&said, TUNNEL_UP).is_none(), "{said:?}");
    assert!(matches!(
        verdict(&said, "vpn.egress-match"),
        Some(Verdict::Pass { .. })
    ));
}

#[tokio::test]
async fn a_guard_that_cannot_be_asked_leaves_the_comparison_standing_and_says_so() {
    let findings = asking(Fake::new(contained()))
        .up(Up::Unasked("Gluetun did not answer".to_owned()))
        .check()
        .run()
        .await;
    assert!(matches!(
        verdict(&findings, "vpn.egress-match"),
        Some(Verdict::Pass { .. })
    ));
    assert_eq!(
        unverified_reason(&findings, TUNNEL_UP),
        Some(format!("{UNASKED}Gluetun did not answer"))
    );
}

#[tokio::test]
async fn a_guard_that_cannot_be_asked_is_said_beside_an_unreachable_engine_too() {
    let mut engine = Fake::new(vec![]);
    engine.reachable = false;
    let findings = asking(engine)
        .up(Up::Unasked("Gluetun did not answer".to_owned()))
        .check()
        .run()
        .await;
    assert!(matches!(
        verdict(&findings, "vpn.tunnel"),
        Some(Verdict::Unverified { .. })
    ));
    assert!(unverified_reason(&findings, TUNNEL_UP).is_some_and(|why| why.starts_with(UNASKED)));
}

#[tokio::test]
async fn a_stopped_stack_says_it_is_stopped_and_that_the_guard_could_not_be_asked() {
    let findings = asking(Fake::new(vec![]))
        .up(Up::Unasked("Gluetun did not answer".to_owned()))
        .check()
        .run()
        .await;
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(matches!(
        verdict(&findings, "vpn"),
        Some(Verdict::Skipped { .. })
    ));
    assert!(unverified_reason(&findings, TUNNEL_UP).is_some_and(|why| why.starts_with(UNASKED)));
}
