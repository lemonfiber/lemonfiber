//! The VPN leak check, driven through its public surface.
//!
//! The check is built on an `#[async_trait]` engine, and async-trait code tested
//! from a `#[cfg(test)]` module in the same file produces phantom coverage from
//! being compiled twice. So — as with the engine adapter — it is exercised from
//! here instead, through the port, where the fake and the test bodies are not
//! themselves counted and the production code is covered once.

use std::sync::Arc;

use common::tunnel::*;

use crate::common;
use lemonfiber_core::config::{PortForward, Protocols, Supported};
use lemonfiber_core::doctor::vpn::{Guard, Pair, Up, VpnCheck, CLIENT_ISOLATED, TUNNEL_UP};
use lemonfiber_core::doctor::{examine, Category, Check, Narrowing, Verdict};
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

/// The check over an engine, with the killswitch scripted.
fn checking(engine: Fake) -> VpnCheck {
    asking(engine).disruptive().check()
}

/// A tunnel and a client that both answer from the same address — the healthy
/// pair every killswitch test starts from.
fn contained() -> Vec<Behavior> {
    vec![
        Behavior::up("gluetun", Some("185.65.1.1")),
        Behavior::up("qbittorrent", Some("185.65.1.1")),
    ]
}

#[tokio::test]
async fn a_killswitch_that_holds_is_proven_by_taking_the_tunnel_away() {
    // The whole point: not inferred from a running container, but established by
    // dropping the tunnel and watching the client's traffic stop with it.
    let findings = checking(Fake::linked(contained(), Link::holding()))
        .run()
        .await;
    assert!(
        matches!(
            verdict(&findings, "vpn.killswitch"),
            Some(Verdict::Pass { .. })
        ),
        "{:?}",
        verdict(&findings, "vpn.killswitch")
    );
    assert!(
        finding(&findings, "vpn.tunnel-restored").is_none(),
        "a tunnel that came back needs no second finding"
    );
}

/// The device taken down is the one traffic leaves by, though the default route names another,
/// as it does where a guard keeps the machine's own way out beside its tunnel.
#[tokio::test]
async fn the_device_taken_away_is_the_tunnels_and_never_the_machines_own() {
    let engine = Arc::new(Fake::linked(contained(), Link::holding()));
    let findings = asking_engine(Arc::clone(&engine))
        .disruptive()
        .check()
        .run()
        .await;
    assert!(matches!(
        verdict(&findings, "vpn.killswitch"),
        Some(Verdict::Pass { .. })
    ));
    assert!(engine.was_dropped() && !engine.is_dropped());
    assert!(!engine.misplaced.load(std::sync::atomic::Ordering::Relaxed));
}

#[tokio::test]
async fn a_killswitch_is_not_proven_where_the_tunnel_was_not_seen_to_be_away() {
    let machines = Link {
        device: Some("eth0"),
        ..Link::holding()
    };
    let engine = Arc::new(Fake::linked(contained(), machines));
    let findings = asking_engine(Arc::clone(&engine))
        .disruptive()
        .check()
        .run()
        .await;
    assert!(unverified_reason(&findings, "vpn.killswitch")
        .is_some_and(|reason| reason.contains("a device that is no tunnel")));
    assert!(!engine.was_dropped(), "what is no tunnel is left alone");

    let back = Link {
        returning: Returning::Unasked,
        ..Link::holding()
    };
    let findings = checking(Fake::linked(contained(), back)).run().await;
    assert!(unverified_reason(&findings, "vpn.killswitch")
        .is_some_and(|reason| reason.contains("not seen to stay down")));
}

#[tokio::test]
async fn a_guard_standing_in_is_compared_and_its_route_put_back() {
    let behaviors = vec![
        Behavior::up("wireguard", Some("185.65.1.1")),
        Behavior::up("qbittorrent", Some("185.65.1.1")),
    ];
    let link = Link {
        returning: Returning::Bare,
        ..Link::holding()
    };
    let findings = asking(Fake::linked(behaviors, link))
        .standing(Pair {
            gateway: "wireguard".to_owned(),
            client: "qbittorrent".to_owned(),
            gateway_name: "WireGuard".to_owned(),
            client_name: "qBittorrent".to_owned(),
        })
        .disruptive()
        .check()
        .run()
        .await;
    for check in ["vpn.tunnel", "vpn.egress-match", "vpn.killswitch"] {
        let said = verdict(&findings, check);
        assert!(matches!(said, Some(Verdict::Pass { .. })), "{said:?}");
    }
    assert!(finding(&findings, "vpn.tunnel-restored").is_none());
}

#[tokio::test]
async fn traffic_that_survives_the_tunnel_is_the_leak_this_check_exists_for() {
    // A stack whose killswitch is a comfortable assumption: the tunnel goes away
    // and the torrents carry on, in the open, from the operator's own address.
    let findings = checking(Fake::linked(
        contained(),
        Link {
            leaks_as: Some("203.0.113.9"),
            ..Link::holding()
        },
    ))
    .run()
    .await;
    let problem = failure(&findings, "vpn.killswitch");
    assert_eq!(problem.as_ref().map(|p| p.severity), Some(Severity::Error));
    assert!(
        problem
            .and_then(|p| p.detail)
            .is_some_and(|detail| detail.contains("203.0.113.9")),
        "the address the world saw is named"
    );
}

#[tokio::test]
async fn a_tunnel_the_test_could_not_put_back_is_reported_twice_over() {
    // This check breaks something on purpose. Failing to restore it is not a
    // footnote on the killswitch verdict — it is its own emergency, and folding
    // the two into one finding would report whichever was written last.
    let findings = checking(Fake::linked(
        contained(),
        Link {
            restore: Restore::Fails,
            ..Link::holding()
        },
    ))
    .run()
    .await;
    assert!(failure(&findings, "vpn.killswitch").is_some());
    let restored = failure(&findings, "vpn.tunnel-restored");
    assert!(
        restored.is_some_and(|problem| problem.summary.contains("did not come back")),
        "the operator is told their tunnel is gone"
    );
}

#[tokio::test]
async fn a_tunnel_that_cannot_be_dropped_disturbs_nothing_and_proves_nothing() {
    // An image with no `ip`, a route with no device, a link that will not move:
    // each leaves the stack exactly as it was, and none of them is a pass.
    let unmovable = [
        Link {
            device: None,
            ..Link::holding()
        },
        Link {
            movable: false,
            ..Link::holding()
        },
    ];
    for link in unmovable {
        let findings = checking(Fake::linked(contained(), link)).run().await;
        assert!(
            unverified_reason(&findings, "vpn.killswitch").is_some(),
            "{link:?} should prove nothing"
        );
    }
    // And no `ip` at all.
    let findings = checking(Fake::new(contained())).run().await;
    assert!(unverified_reason(&findings, "vpn.killswitch").is_some());
}

#[tokio::test]
async fn a_pair_that_is_not_both_running_is_not_tested_against() {
    // Nothing to drop, or nothing to ask afterwards. Either way the stack is left
    // exactly as it was found.
    let down_gateway = vec![
        Behavior {
            running: false,
            ..Behavior::up("gluetun", Some("185.65.1.1"))
        },
        Behavior::up("qbittorrent", Some("185.65.1.1")),
    ];
    let findings = checking(Fake::linked(down_gateway, Link::holding()))
        .run()
        .await;
    assert!(unverified_reason(&findings, "vpn.killswitch")
        .is_some_and(|reason| reason.contains("tunnel container is not running")));

    let down_client = vec![
        Behavior::up("gluetun", Some("185.65.1.1")),
        Behavior {
            running: false,
            ..Behavior::up("qbittorrent", Some("185.65.1.1"))
        },
    ];
    let findings = checking(Fake::linked(down_client, Link::holding()))
        .run()
        .await;
    assert!(unverified_reason(&findings, "vpn.killswitch")
        .is_some_and(|reason| reason.contains("download client is not running")));
}

#[tokio::test]
async fn a_tunnel_container_that_will_not_take_a_command_is_left_alone() {
    // The route cannot even be read, so there is nothing to drop and nothing is.
    let findings = checking(Fake::linked(
        vec![
            Behavior {
                exec_fails: true,
                ..Behavior::up("gluetun", Some("185.65.1.1"))
            },
            Behavior::up("qbittorrent", Some("185.65.1.1")),
        ],
        Link::holding(),
    ))
    .run()
    .await;
    assert!(unverified_reason(&findings, "vpn.killswitch")
        .is_some_and(|reason| reason.contains("no route to the internet")));
}

#[tokio::test]
async fn a_client_already_off_the_internet_proves_nothing_about_the_killswitch() {
    // It would answer "blocked" whatever the killswitch does, so reading that as
    // a pass would be the comfortable falsehood again in a new place.
    let findings = checking(Fake::linked(
        vec![
            Behavior::up("gluetun", Some("185.65.1.1")),
            Behavior::up("qbittorrent", None),
        ],
        Link::holding(),
    ))
    .run()
    .await;
    assert!(unverified_reason(&findings, "vpn.killswitch")
        .is_some_and(|reason| reason.contains("prove nothing")));
}

#[tokio::test]
async fn without_the_flag_nothing_is_touched_and_the_operator_is_told_how_to_ask() {
    let subject = asking(Fake::linked(contained(), Link::holding())).check();
    let findings = subject.run().await;
    assert!(unverified_reason(&findings, "vpn.killswitch")
        .is_some_and(|reason| reason.contains("interrupts transfers")));
}

/// The suite as it is actually run, over an engine the test keeps hold of, so what
/// state the check left the tunnel in can be asked afterwards.
async fn suite_over(engine: &Arc<Fake>) -> lemonfiber_core::model::DoctorReport {
    let checks: Vec<Box<dyn Check>> = vec![Box::new(
        asking_engine(Arc::clone(engine)).disruptive().check(),
    )];
    examine(&checks, &Narrowing::Suite).await
}

/// A probe that outlasts the budget still leaves the tunnel up.
///
/// The suite abandons a check at its budget by dropping the future it is awaiting, and
/// a dropped future runs no further code. Nothing between taking the tunnel away and
/// putting it back may therefore be allowed to reach that moment: a client cut off with
/// the tunnel is exactly the thing likeliest to stop answering, and the restore behind
/// it is the one part of this check that must always happen.
#[tokio::test(start_paused = true)]
async fn a_probe_that_outlasts_the_budget_leaves_the_tunnel_up_all_the_same() {
    let engine = Arc::new(Fake::linked(
        contained(),
        Link {
            probe_hangs: true,
            ..Link::holding()
        },
    ));

    let report = suite_over(&engine).await;

    assert!(
        !engine.is_dropped(),
        "the tunnel was taken away and never put back: {report:?}"
    );
    assert!(
        unverified_reason(&report.findings, "vpn.killswitch")
            .is_some_and(|reason| reason.contains("could not be asked")),
        "a client that never answered proves nothing: {report:?}"
    );
}

/// Putting it back is bounded too, so a restore that never answers is reported as the
/// emergency it is rather than holding the run open until the suite gives up on it.
#[tokio::test(start_paused = true)]
async fn a_restore_that_never_answers_is_reported_rather_than_waited_on() {
    let engine = Arc::new(Fake::linked(
        contained(),
        Link {
            restore: Restore::Silent,
            ..Link::holding()
        },
    ));

    let report = suite_over(&engine).await;

    let restored = failure(&report.findings, "vpn.tunnel-restored");
    assert!(
        restored.is_some_and(|problem| problem.summary.contains("did not come back")),
        "the operator is told the tunnel is gone rather than left waiting: {report:?}"
    );
}

/// A budget already spent by the reads before it is not enough to drop the tunnel and
/// be sure of putting it back, so the tunnel is not dropped at all.
#[tokio::test(start_paused = true)]
async fn a_budget_already_spent_never_takes_the_tunnel_away() {
    let engine = Arc::new(Fake::linked(
        contained(),
        Link {
            route_takes: 20,
            ..Link::holding()
        },
    ));

    let report = suite_over(&engine).await;

    assert!(
        !engine.is_dropped(),
        "nothing should have been disturbed: {report:?}"
    );
    assert!(
        unverified_reason(&report.findings, "vpn.killswitch")
            .is_some_and(|reason| reason.contains("too little of this check's time")),
        "{report:?}"
    );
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
