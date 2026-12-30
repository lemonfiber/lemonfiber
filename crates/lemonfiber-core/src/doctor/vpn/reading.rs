//! What the VPN panel shows.
//!
//! The dashboard asks a different question of the tunnel than the check does: not
//! "is this safe" but "what is it doing". Both rest on the same container reads, so
//! the panel's pass lives beside the check rather than growing its own probes — a
//! panel and a diagnostic disagreeing about the tunnel is the one thing sharing
//! those probes exists to prevent.

use lemonfiber_manifest::Manifest;

use crate::config::Supported;
use crate::ports::docker::Engine;

use super::leak::Reach;
use super::pair::{resolve_pair, Pair};
use super::probe::{addresses, exit_country, find};
use super::up::{could_not_be_asked, Up};

/// The dashboard's VPN telemetry, or why it is not available — a small reading the
/// panel maps directly, kept apart from the leak check's `Verdict`s so the panel
/// need not read one.
pub(crate) enum VpnReading {
    /// This stack has no VPN-contained torrent client, or the operator chose torrents
    /// without a VPN, so the panel does not apply.
    NotApplicable,
    /// The tunnel could not be read; the reason the panel shows.
    Unavailable(String),
    /// The tunnel answered.
    Ready(Tunnel),
}

/// What the tunnel answered, for a panel to show.
pub(crate) struct Tunnel {
    /// The tunnel's exit address.
    pub exit_ip: String,
    /// Its country, where the endpoint supplied one.
    pub country: Option<String>,
    /// The provider's forwarded port, where forwarding is on and granted.
    pub forwarded_port: Option<u16>,
    /// Whether the download client's egress matches the tunnel's.
    pub egress_matches: bool,
    /// Why the egress guard could not be asked whether its tunnel is up, where it could
    /// not, the exit then read without its answer.
    pub guard_unasked: Option<String>,
}

/// Read what the VPN panel shows: the tunnel's exit address and country, beside the
/// `forwarded` port the caller asked the egress guard for, and whether the download
/// client's egress matches the tunnel's — the one thing that proves traffic leaves
/// through it. The same containers and exec-reads the leak check uses, shaped for a
/// panel rather than a verdict.
///
/// The guard's answer to `up`, which the caller asks first, comes before any of it: a
/// guard reporting its tunnel down leaves the panel unavailable saying so, with no
/// container asked, and one that could not be asked has the reading say so beside
/// whatever it read.
///
/// Every read costs a round-trip into a container and a request to each IP-echo
/// service, so the dashboard reads this at the VPN panel's own pace rather than on
/// every refresh — the tunnel's address changes rarely.
pub(crate) async fn read_vpn(
    engine: &dyn Engine,
    project: &str,
    manifest: &Manifest,
    supported: Supported,
    echoes: Vec<String>,
    told: Told,
) -> VpnReading {
    if !supported.tunnelled() {
        return VpnReading::NotApplicable;
    }
    let Some(pair) = told.standing.or_else(|| resolve_pair(manifest)) else {
        return VpnReading::NotApplicable;
    };
    let unasked = match told.up {
        Some(Up::Down(guard)) => return VpnReading::Unavailable(guard.reports_down()),
        Some(Up::Unasked(why)) => Some(could_not_be_asked(&why)),
        Some(Up::Up) | None => None,
    };
    match tunnel(engine, project, &pair, &echoes, told.forwarded).await {
        Ok(read) => VpnReading::Ready(Tunnel {
            guard_unasked: unasked,
            ..read
        }),
        Err(reason) => VpnReading::Unavailable(match unasked {
            Some(unasked) => format!("{reason}; {unasked}"),
            None => reason,
        }),
    }
}

/// What the caller asked the egress guard over its contract before the panel is read.
pub(crate) struct Told {
    /// Its answer to `up`; nothing where it was not asked.
    pub up: Option<Up>,
    /// The port it forwards, where forwarding is on and it granted one.
    pub forwarded: Option<u16>,
    /// The guard and the client in force; nothing where the ones the stack declares are.
    pub standing: Option<Pair>,
}

/// The tunnel's exit, read from the containers, or why it could not be.
async fn tunnel(
    engine: &dyn Engine,
    project: &str,
    pair: &Pair,
    echoes: &[String],
    forwarded: Option<u16>,
) -> Result<Tunnel, String> {
    let Ok(containers) = engine.list(project).await else {
        return Err(
            "the container engine could not be reached, so the VPN could not be asked".to_owned(),
        );
    };
    let gateway_container = find(&containers, &pair.gateway);

    if echoes.is_empty() {
        return Err(
            "leak detection is switched off, so the tunnel's egress cannot be read".to_owned(),
        );
    }
    // The panel compares the same way the check does, so it reads the same number
    // — a panel and a diagnostic disagreeing about the tunnel is the one thing
    // sharing these probes exists to prevent.
    let (gateway, gateway_seen) = addresses(engine, gateway_container, echoes).await;
    if let Some(disagreement) = gateway_seen.said() {
        return Err(disagreement);
    }
    let echo = echoes.first().map_or("", String::as_str);
    // The country is the gateway's, asked only where the gateway both answered and
    // is a container we can ask — the same case that yields an address. The
    // catch-all absorbs every other combination (including the address-without-a-
    // container that cannot occur), so there is no unreachable arm to leave
    // uncovered.
    let country = match (&gateway, gateway_container) {
        (Reach::Address(_), Some(container)) => exit_country(engine, container, echo).await,
        _ => None,
    };
    match gateway {
        Reach::Address(exit_ip) => {
            let (client, _) = addresses(engine, find(&containers, &pair.client), echoes).await;
            let egress_matches = matches!(&client, Reach::Address(ip) if *ip == exit_ip);
            Ok(Tunnel {
                exit_ip,
                country,
                forwarded_port: forwarded,
                egress_matches,
                guard_unasked: None,
            })
        }
        Reach::Down => Err("the VPN tunnel is not running".to_owned()),
        Reach::Blocked | Reach::Unreadable => {
            Err("the VPN tunnel did not return an exit address".to_owned())
        }
        Reach::Unknown => Err("the VPN container could not be reached".to_owned()),
    }
}
