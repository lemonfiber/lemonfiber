//! The killswitch test, driven through the check's public surface: the tunnel taken away,
//! the client asked, and the tunnel put back.

use std::sync::Arc;

use common::tunnel::*;

use crate::common;
use lemonfiber_core::doctor::vpn::{Pair, VpnCheck};
use lemonfiber_core::doctor::{examine, Check, Narrowing, Verdict};
use lemonfiber_core::error::Severity;

/// The check over an engine, with the killswitch scripted.
fn checking(engine: Fake) -> VpnCheck {
    asking(engine).disruptive().check()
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
async fn a_client_that_cannot_be_asked_with_the_tunnel_away_proves_nothing() {
    let refusing = Link {
        probe: Probe::Refuses,
        ..Link::holding()
    };
    let findings = checking(Fake::linked(contained(), refusing)).run().await;
    assert!(unverified_reason(&findings, "vpn.killswitch")
        .is_some_and(|reason| reason.contains("could not be asked")));
}

/// The client is asked by address: with none it reaches, its traffic stopping could not be told
/// from a name that was not looked up, so the tunnel is left alone.
#[tokio::test]
async fn a_client_that_can_be_asked_by_no_address_leaves_the_tunnel_alone() {
    let engine = Arc::new(Fake::linked(contained(), Link::holding()));
    let findings = asking_engine(Arc::clone(&engine))
        .echoing(&["ifconfig.me"])
        .disruptive()
        .check()
        .run()
        .await;
    assert!(unverified_reason(&findings, "vpn.killswitch")
        .is_some_and(|reason| reason.contains("no address outside was found")));
    assert!(!engine.was_dropped());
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
            moving: Moving::Refused,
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
            probe: Probe::Hangs,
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

/// An engine that took the tunnel away and never said so leaves it up all the same.
#[tokio::test(start_paused = true)]
async fn a_tunnel_taken_away_without_an_answer_is_put_back() {
    let engine = Arc::new(Fake::linked(
        contained(),
        Link {
            moving: Moving::Silent,
            ..Link::holding()
        },
    ));

    let report = suite_over(&engine).await;

    assert!(
        engine.was_dropped() && !engine.is_dropped(),
        "the tunnel was taken away and never put back: {report:?}"
    );
    assert!(
        finding(&report.findings, "vpn.tunnel-restored").is_none(),
        "{report:?}"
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
