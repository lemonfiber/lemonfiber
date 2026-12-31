//! The VPN panel, and what the summary reads across from it.

use super::*;
use crate::test_support::egress;

#[tokio::test]
async fn the_vpn_panel_shows_the_tunnel_when_it_answers() {
    let ctx = vpn_ctx(
        tunnel_engine(true, Some(healthy_tunnel())),
        vec!["https://echo".to_owned()],
        forwarding(),
        Protocols::both(),
    );
    assert!(
        matches!(vpn_panel(&ctx).await, Some(Panel::Ready(v))
            if v.exit_ip == "203.0.113.7"
                && v.country == "NL"
                && v.forwarded_port == Some(51413)
                && v.egress_matches
                && v.guard_unasked.is_none()),
        "the tunnel's exit, country, forwarded port, and a matching egress"
    );
}

/// The VPN panel over a healthy tunnel, the egress guard answering what `routes` script
/// and leak detection on where `echoing`.
async fn guarded_panel(routes: Vec<(&'static str, Answer)>, echoing: bool) -> Option<Panel<Vpn>> {
    let echo = if echoing {
        vec!["https://echo".to_owned()]
    } else {
        Vec::new()
    };
    let ctx = guarded_vpn_ctx(
        tunnel_engine(true, Some(healthy_tunnel())),
        (echo, forwarding(), Protocols::both()),
        routes,
    );
    vpn_panel(&ctx).await
}

/// The panel is of the guard in force and the client in its network, whoever brings it.
#[tokio::test]
async fn the_panel_reads_the_guard_in_force_where_another_brings_it() {
    let ctx = egress::in_force("vpn-panel-in-force");
    let panel = vpn_panel(&ctx).await;
    assert!(
        matches!(&panel, Some(Panel::Ready(v))
            if v.exit_ip == egress::SEEN && v.egress_matches),
        "{panel:?}"
    );
}

/// What the panel says where the guard could not be asked, with nothing after it.
const UNASKED: &str = "the egress guard could not be asked whether its tunnel is up: ";

#[tokio::test]
async fn a_guard_reporting_its_tunnel_down_leaves_the_panel_unavailable_naming_it() {
    let panel = guarded_panel(vec![guard::up(false), guard::forwarding(Some(51413))], true).await;
    assert!(
        matches!(&panel, Some(Panel::Unavailable { reason })
            if reason == "Gluetun reports its tunnel down"),
        "{panel:?}"
    );
}

/// Whether `panel` read the healthy tunnel's exit with `forwarded`, saying the guard
/// could not be asked.
fn read_unasked(panel: Option<&Panel<Vpn>>, forwarded: Option<u16>) -> bool {
    matches!(panel, Some(Panel::Ready(v))
        if v.exit_ip == "203.0.113.7"
            && v.egress_matches
            && v.forwarded_port == forwarded
            && v.guard_unasked.as_deref().is_some_and(|why| why.starts_with(UNASKED)
                && why.contains("Gluetun")))
}

#[tokio::test]
async fn a_guard_that_cannot_be_asked_leaves_the_exit_read_and_says_so() {
    let panel = guarded_panel(vec![guard::forwarding(Some(51413))], true).await;
    assert!(read_unasked(panel.as_ref(), Some(51413)), "{panel:?}");
}

#[tokio::test]
async fn a_guard_answering_up_outside_its_contract_is_said_and_asked_nothing_more_over_it() {
    let panel = guarded_panel(
        vec![
            (guard::operation("up"), Answer::reply(200, "\"yes\"")),
            guard::forwarding(Some(51413)),
        ],
        true,
    )
    .await;
    assert!(read_unasked(panel.as_ref(), None), "{panel:?}");
}

#[tokio::test]
async fn a_panel_unavailable_for_another_reason_still_says_the_guard_was_not_asked() {
    let panel = guarded_panel(vec![guard::forwarding(Some(51413))], false).await;
    assert!(
        matches!(&panel, Some(Panel::Unavailable { reason })
            if reason.starts_with("leak detection is switched off")
                && reason.contains(&format!("; {UNASKED}"))),
        "{panel:?}"
    );
}

#[tokio::test]
async fn a_panel_whose_address_services_contradict_each_other_says_so() {
    // The panel compares the same number the check does, so it has to refuse
    // the same way: an address chosen from among contradictory ones would show
    // an exit IP the operator could not rely on, beside a tick.
    let tunnel = Tunnel {
        second_opinion: Some("198.51.100.9"),
        ..healthy_tunnel()
    };
    let ctx = vpn_ctx(
        tunnel_engine(true, Some(tunnel)),
        vec![
            "https://first.example".to_owned(),
            "https://second.example".to_owned(),
        ],
        forwarding(),
        Protocols::both(),
    );
    assert!(
        matches!(vpn_panel(&ctx).await, Some(Panel::Unavailable { reason })
            if reason.contains("disagree")),
        "the panel states it rather than picking one"
    );
}

#[tokio::test]
async fn a_client_whose_egress_differs_from_the_tunnel_is_flagged() {
    let tunnel = Tunnel {
        client_ip: Some("198.51.100.9"),
        ..healthy_tunnel()
    };
    let ctx = vpn_ctx(
        tunnel_engine(true, Some(tunnel)),
        vec!["https://echo".to_owned()],
        forwarding(),
        Protocols::both(),
    );
    assert!(matches!(vpn_panel(&ctx).await, Some(Panel::Ready(v)) if !v.egress_matches));
}

#[tokio::test]
async fn a_tunnel_that_is_not_running_leaves_the_panel_unavailable() {
    let ctx = vpn_ctx(
        tunnel_engine(false, Some(healthy_tunnel())),
        vec!["https://echo".to_owned()],
        forwarding(),
        Protocols::both(),
    );
    assert!(matches!(
        vpn_panel(&ctx).await,
        Some(Panel::Unavailable { .. })
    ));
}

#[tokio::test]
async fn a_tunnel_that_returns_no_address_is_unavailable() {
    let tunnel = Tunnel {
        gateway_ip: None,
        ..healthy_tunnel()
    };
    let ctx = vpn_ctx(
        tunnel_engine(true, Some(tunnel)),
        vec!["https://echo".to_owned()],
        forwarding(),
        Protocols::both(),
    );
    assert!(matches!(
        vpn_panel(&ctx).await,
        Some(Panel::Unavailable { .. })
    ));
}

#[tokio::test]
async fn a_tunnel_the_engine_cannot_exec_is_unavailable() {
    // The gateway is up but the engine has nothing scripted, so the exec fails.
    let ctx = vpn_ctx(
        tunnel_engine(true, None),
        vec!["https://echo".to_owned()],
        forwarding(),
        Protocols::both(),
    );
    assert!(matches!(
        vpn_panel(&ctx).await,
        Some(Panel::Unavailable { .. })
    ));
}

#[tokio::test]
async fn an_unreachable_engine_leaves_the_vpn_panel_unavailable() {
    let ctx = vpn_ctx(
        Reporting::absent(),
        vec!["https://echo".to_owned()],
        forwarding(),
        Protocols::both(),
    );
    assert!(matches!(
        vpn_panel(&ctx).await,
        Some(Panel::Unavailable { .. })
    ));
}

#[tokio::test]
async fn leak_detection_switched_off_leaves_the_egress_unreadable() {
    let ctx = vpn_ctx(
        tunnel_engine(true, Some(healthy_tunnel())),
        Vec::new(),
        forwarding(),
        Protocols::both(),
    );
    assert!(matches!(
        vpn_panel(&ctx).await,
        Some(Panel::Unavailable { .. })
    ));
}

#[tokio::test]
async fn a_stack_without_a_torrent_client_has_no_vpn_panel() {
    let ctx = vpn_ctx(
        tunnel_engine(true, Some(healthy_tunnel())),
        vec!["https://echo".to_owned()],
        forwarding(),
        Protocols {
            torrent: false,
            usenet: true,
        },
    );
    assert!(vpn_panel(&ctx).await.is_none());
}

#[tokio::test]
async fn torrents_chosen_without_a_vpn_have_no_vpn_panel() {
    let mut ctx = vpn_ctx(
        tunnel_engine(true, Some(healthy_tunnel())),
        vec!["https://echo".to_owned()],
        forwarding(),
        Protocols::both(),
    );
    ctx.settings.vpn_declined = true;
    let panel = vpn_panel(&ctx).await;
    assert!(panel.is_none());
    assert_eq!(
        super::super::egress(panel.as_ref()),
        crate::health::Egress::NotApplicable
    );
}

#[tokio::test]
async fn port_forwarding_off_reads_no_forwarded_port() {
    let ctx = vpn_ctx(
        tunnel_engine(true, Some(healthy_tunnel())),
        vec!["https://echo".to_owned()],
        PortForward::default(),
        Protocols::both(),
    );
    assert!(matches!(vpn_panel(&ctx).await, Some(Panel::Ready(v)) if v.forwarded_port.is_none()));
}

#[tokio::test]
async fn a_provider_that_granted_no_port_reads_none() {
    let ctx = guarded_vpn_ctx(
        tunnel_engine(true, Some(healthy_tunnel())),
        (
            vec!["https://echo".to_owned()],
            forwarding(),
            Protocols::both(),
        ),
        vec![guard::up(true), guard::forwarding(None)],
    );
    assert!(matches!(vpn_panel(&ctx).await, Some(Panel::Ready(v)) if v.forwarded_port.is_none()));
}

#[tokio::test]
async fn a_tunnel_without_a_country_still_reads() {
    let tunnel = Tunnel {
        country: None,
        ..healthy_tunnel()
    };
    let ctx = vpn_ctx(
        tunnel_engine(true, Some(tunnel)),
        vec!["https://echo".to_owned()],
        forwarding(),
        Protocols::both(),
    );
    assert!(matches!(vpn_panel(&ctx).await, Some(Panel::Ready(v)) if v.country.is_empty()));
}

#[tokio::test]
async fn a_stack_that_cannot_be_read_leaves_the_vpn_panel_unavailable() {
    // An unreadable stack: the manifest resolves to a reason, and the driver
    // carries it into the panel rather than omitting it.
    let settings = Settings {
        protocols: Protocols::both(),
        data_root: Some(PathBuf::from("/srv/media")),
        ip_echo: vec!["https://echo".to_owned()],
        port_forward: forwarding(),
        ..Settings::default()
    };
    let ctx = a_context()
        .engine(Arc::new(tunnel_engine(true, Some(healthy_tunnel()))))
        .over(nowhere())
        .settings(settings)
        .build();
    assert!(matches!(
        vpn_panel(&ctx).await,
        Some(Panel::Unavailable { .. })
    ));
}

#[tokio::test]
async fn a_torrent_stack_with_no_vpn_pair_does_not_apply() {
    use crate::doctor::vpn::{read_vpn, Told, Up, VpnReading};
    let manifest = lemonfiber_manifest::Manifest {
        schema_version: 1,
        stack_version: String::new(),
        min_cli_version: String::new(),
        include: Vec::new(),
        profiles: Vec::new(),
        forms: Vec::new(),
        services: Vec::new(),
        removed: Vec::new(),
        wirings: Vec::new(),
    };
    let reading = read_vpn(
        &Reporting::absent(),
        "lemonfiber",
        &manifest,
        Protocols::both().into(),
        vec!["https://echo".to_owned()],
        Told {
            up: Some(Up::Up),
            forwarded: Some(51413),
            standing: None,
        },
    )
    .await;
    assert!(matches!(reading, VpnReading::NotApplicable));
}

#[test]
fn the_tunnel_panel_reads_across_to_the_summary_without_losing_the_middle_case() {
    use crate::health::Egress;
    // No panel is no VPN to be wrong about; a panel that could not be filled is
    // unverified rather than fine — the distinction the summary rests on.
    assert_eq!(super::super::egress(None), Egress::NotApplicable);
    assert_eq!(
        super::super::egress(Some(&Panel::unavailable("the gateway did not answer"))),
        Egress::Unreadable
    );
    assert_eq!(
        super::super::egress(Some(&vpn_panel_with(true))),
        Egress::Behind
    );
    assert_eq!(
        super::super::egress(Some(&vpn_panel_with(false))),
        Egress::Leaking
    );
    assert_eq!(super::super::egress(Some(&Panel::Pending)), Egress::Awaited);
}

#[tokio::test]
async fn a_healthy_stack_leaking_outside_the_tunnel_is_summarised_as_critical() {
    // The case the summary exists for, end to end: every container the engine
    // reports is healthy, and the download client's traffic is not behind the
    // tunnel. A count of running containers would call this fine.
    let tunnel = Tunnel {
        client_ip: Some("198.51.100.9"),
        ..healthy_tunnel()
    };
    let ctx = vpn_ctx(
        tunnel_engine(true, Some(tunnel)),
        vec!["https://echo".to_owned()],
        forwarding(),
        Protocols::both(),
    );
    let snapshot = gather(&ctx, None).await;
    assert_eq!(snapshot.health.standing, Standing::Critical);
    // And the screen itself is fine, which is a separate matter entirely.
    assert_eq!(snapshot.telemetry, Telemetry::Live);
}

#[tokio::test]
async fn a_stack_behind_its_tunnel_with_nothing_wrong_is_healthy() {
    let ctx = vpn_ctx(
        tunnel_engine(true, Some(healthy_tunnel())),
        vec!["https://echo".to_owned()],
        forwarding(),
        Protocols::both(),
    );
    let snapshot = gather(&ctx, None).await;
    assert_eq!(snapshot.health.standing, Standing::Healthy);
    assert_eq!(snapshot.health.said(), "healthy");
}
