//! Proving torrent traffic genuinely leaves through the tunnel.
//!
//! A running tunnel container proves nothing about the download client's
//! traffic, and checking an address in a browser tells you about the browser.
//! The only honest test is to ask each container, from inside its own network
//! namespace, for its public address and compare: if the client shares the
//! tunnel's namespace the answers must match, and if that sharing ever broke the
//! difference is immediately visible.
//!
//! lemonfiber runs the query inside the containers rather than reaching the
//! network itself, so the one third-party dependency belongs to the containers
//! and stays disableable.
//!
//! See `.docs/architecture/module-layout.md`.

mod echo;
mod findings;
mod forwarding;
mod killswitch;
mod leak;
mod pair;
mod port_forward;
mod probe;
mod reading;
mod up;

use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_manifest::Manifest;

use super::{Category, Check, Finding, Verdict};
use crate::config::{PortForward, Supported};
use crate::ports::docker::{Container, Engine};

pub use echo::Seen;
use findings::{
    assemble, disagreeing, killswitch_findings, port_mismatch, skipped, unprotected,
    unreachable_engine,
};
pub use forwarding::{Answer, Forwarding};
use leak::{labelled, Reach};
pub(crate) use pair::resolve_pair;
use pair::torrent_client;
pub use pair::Pair;
pub use port_forward::Grant;
use probe::{addresses, exit_country, find, public_address};

pub use crate::error::codes::vpn::CLIENT_ISOLATED;
pub use crate::error::codes::vpn::KILLSWITCH_LEAKS;
pub(crate) use reading::{read_vpn, Told, VpnReading};
pub use up::{Guard, Up, CHECK as TUNNEL_UP};

/// Why the port-forward check does not apply when the switch is off.
const NOT_ENABLED: &str = "port forwarding is not enabled, so there is no forwarded port to verify";

/// Why no check of a tunnel applies where the operator chose torrents without a VPN.
pub(crate) const NOT_CONFIGURED: &str =
    "no VPN is configured: torrents run without one, as chosen at \
     setup, so every peer sees this connection's own address";

/// The VPN leak check: compare the client's egress against the tunnel's.
pub struct VpnCheck {
    engine: Arc<dyn Engine>,
    project: String,
    echo: Vec<String>,
    /// What the download client says it is listening on, where it could be asked.
    /// Read by the caller: this check speaks to containers, not to services.
    listening: Option<u16>,
    /// What the egress guard said it was forwarded, asked by the caller over
    /// `network.egress-guard` for the same reason.
    granted: Grant,
    /// What the egress guard answered asked whether its tunnel is up, asked by the
    /// caller over `network.egress-guard` for the same reason.
    up: Option<Up>,
    target: Target,
    port_forward: PortForward,
    disruptive: bool,
}

/// What the operator asked for, and what was read on their behalf, gathered so
/// the check takes one value rather than a row of loose arguments whose order is
/// the only thing keeping them apart.
pub struct Asked {
    /// What the configuration supports: the download protocols, and whether torrents
    /// were chosen without a VPN.
    pub supported: Supported,
    /// The address services to compare egress against; empty switches leak
    /// detection off.
    pub echo: Vec<String>,
    /// What the download client says it is listening on, where it could be asked.
    /// Read by the caller: this check speaks to containers, not to services.
    pub listening: Option<u16>,
    /// What the egress guard answered asked for its forwarded port, read by the caller
    /// over `network.egress-guard` for the same reason.
    pub granted: Grant,
    /// What the egress guard answered asked whether its tunnel is up, read by the caller
    /// over `network.egress-guard` before anything else it asks; nothing where it was not
    /// asked, as where torrents run without a VPN.
    pub up: Option<Up>,
    /// The guard and the client in force, read by the caller; nothing where the ones the
    /// stack declares are.
    pub standing: Option<Pair>,
    /// What was asked for around port forwarding.
    pub port_forward: PortForward,
    /// Whether the killswitch may be proven by breaking the tunnel.
    pub disruptive: bool,
}

/// Whether the check applies, and against what.
enum Target {
    /// The pair to compare.
    Pair(Pair),
    /// Torrents are configured and nothing contains them.
    Unprotected,
    /// The check does not apply, and why.
    Skip(String),
}

impl VpnCheck {
    /// A VPN check for the given stack, or one that reports why it does not
    /// apply.
    ///
    /// The pair is resolved once, up front: without torrents configured there is
    /// nothing to contain, and a stack that declares no VPN-contained client has
    /// nothing to compare.
    ///
    /// `disruptive` records that the operator opted into the checks that disturb
    /// the running system — the killswitch test is one — so the killswitch
    /// finding can speak to what that will and will not yet do.
    #[must_use]
    pub fn new(
        engine: Arc<dyn Engine>,
        project: String,
        manifest: &Manifest,
        asked: Asked,
    ) -> Self {
        let Asked {
            supported,
            echo,
            listening,
            granted,
            up,
            standing,
            port_forward,
            disruptive,
        } = asked;
        let target = if supported.unguarded() {
            Target::Skip(NOT_CONFIGURED.to_owned())
        } else if supported.protocols.torrent {
            // A pair that will not resolve is two different situations, and only
            // one of them is a skip. A stack with a torrent client and nothing
            // containing it is the arrangement this whole category exists to
            // catch — reported as "does not apply" it reads as though the check
            // found nothing to look at, while what it found is traffic leaving
            // under the operator's own address. A stack with no torrent client at
            // all has nothing to protect, whatever the setting says.
            standing.or_else(|| resolve_pair(manifest)).map_or_else(
                || {
                    if torrent_client(manifest) {
                        Target::Unprotected
                    } else {
                        Target::Skip("this stack declares no torrent client to contain".to_owned())
                    }
                },
                Target::Pair,
            )
        } else {
            Target::Skip("torrent downloads are not configured".to_owned())
        };
        Self {
            engine,
            project,
            echo,
            listening,
            granted,
            up,
            target,
            port_forward,
            disruptive,
        }
    }

    /// Ask one container for its public address.
    async fn reach(&self, container: Option<&Container>, echo: &str) -> Reach {
        public_address(self.engine.as_ref(), container, echo).await
    }

    /// The tunnel's exit country, best effort — reported where the endpoint can
    /// supply it, omitted rather than guessed where it cannot.
    async fn country(&self, container: &Container, echo: &str) -> Option<String> {
        exit_country(self.engine.as_ref(), container, echo).await
    }
}

/// The budget the tunnel check runs under, whether or not it may disturb the tunnel.
///
/// Known before the check is built, because a diagnosis builds it only once it runs
/// and the budget has to cover the building too.
pub(crate) const fn budget_for(disruptive: bool) -> std::time::Duration {
    if disruptive {
        crate::doctor::CHECK_BUDGET.saturating_add(killswitch::DISTURBANCE)
    } else {
        crate::doctor::CHECK_BUDGET
    }
}

#[async_trait]
impl Check for VpnCheck {
    fn category(&self) -> Category {
        Category::Vpn
    }

    /// A run that may drop the tunnel is allowed the ordinary budget and the
    /// disturbance on top of it, rather than one budget covering both.
    ///
    /// The reads before the killswitch are the reads every other check makes and want
    /// the same time for them; the tunnel coming back is not something to compete with
    /// them for. Sharing one budget would mean a stack slow enough to spend it is a
    /// stack whose killswitch is never proven — and the check refusing to disturb
    /// anything is the only safe thing it could do at that point.
    fn budget(&self) -> std::time::Duration {
        budget_for(self.disruptive)
    }

    async fn run(&self) -> Vec<Finding> {
        ran(self).await
    }
}

/// Whether the tunnel is up, and whether traffic is actually inside it.
///
/// The guard's own answer comes first: one that says its tunnel is down is the whole
/// report, and no container is asked for an address. One that could not be asked leaves
/// the check to run as it would without it, and says so beside whatever it found.
async fn ran(check: &VpnCheck) -> Vec<Finding> {
    // Read now rather than where the killswitch needs it: what it has to know is
    // how much of the run is already spent, and only the start of the run can say.
    let deadline = tokio::time::Instant::now() + check.budget();
    let pair = match &check.target {
        Target::Skip(reason) => return vec![skipped(reason.clone())],
        Target::Unprotected => return vec![unprotected()],
        Target::Pair(pair) => pair,
    };
    let unasked = match &check.up {
        Some(Up::Down(guard)) => return vec![up::down(guard)],
        Some(Up::Unasked(why)) => Some(up::unasked(why)),
        Some(Up::Up) | None => None,
    };

    let mut findings = match check.engine.list(&check.project).await {
        // The engine being unreachable is a reason the checks could not run,
        // never a report that the stack is safe.
        Err(_) => unlisted(check, pair),
        // Nothing is running, so the comparison collapses to one line rather than
        // repeating "cannot check, nothing is up" for each finding — the port-forward
        // finding included, since the guard answering it is not there either.
        Ok(containers) if containers.is_empty() => {
            vec![skipped("the stack is not running".to_owned())]
        }
        Ok(containers) => compared(check, pair, &containers, deadline).await,
    };
    findings.extend(unasked);
    findings
}

/// The findings where the engine could not be listed.
///
/// Leak detection being switched off is an opt-out that still holds here: the
/// operator asked not to be told about egress, so it stays skipped rather than
/// becoming an unverified engine finding — while port forwarding, which they did ask
/// for, reports.
fn unlisted(check: &VpnCheck, pair: &Pair) -> Vec<Finding> {
    if check.echo.is_empty() {
        vec![
            skipped("leak detection is switched off".to_owned()),
            check.port_forward_finding(),
        ]
    } else {
        unreachable_engine(pair, check.port_forward_finding(), check.disruptive)
    }
}

/// The tunnel's and the client's addresses compared, over a running stack.
async fn compared(
    check: &VpnCheck,
    pair: &Pair,
    containers: &[Container],
    deadline: tokio::time::Instant,
) -> Vec<Finding> {
    let gateway_container = find(containers, &pair.gateway);

    // Port forwarding is what the guard answered rather than the IP-echo
    // comparison, so it is established even where the operator has switched leak
    // detection off.
    let port_forward = check.port_forward_finding();
    // A client on the wrong port is a separate fact from a port having been
    // granted, and fails separately — so it is its own finding rather than a
    // clause inside that one.
    let mismatch = match (check.granted, check.listening) {
        (Grant::Port(granted), Some(listening)) if granted != listening => {
            Some(port_mismatch(granted, listening))
        }
        _ => None,
    };

    if check.echo.is_empty() {
        return vec![
            skipped("leak detection is switched off".to_owned()),
            port_forward,
        ];
    }
    // The first source is what the single-answer reads still use — the country
    // and the killswitch probe, neither of which is a comparison and so neither
    // of which gains anything from a second opinion.
    let echo = check.echo.first().map_or("", String::as_str);

    let client_container = find(containers, &pair.client);

    // Every configured source is asked, so a single one that is wrong cannot
    // make the check say `pass` while traffic leaves in the clear.
    let (gateway, gateway_seen) =
        addresses(check.engine.as_ref(), gateway_container, &check.echo).await;
    let (client, client_seen) =
        addresses(check.engine.as_ref(), client_container, &check.echo).await;

    // The exit country only means anything where the tunnel answered, and is
    // one extra request, so it is asked for only then. Awaited into a plain
    // value first: a block whose last statement is an await leaves its own
    // closing brace unmarked by coverage.
    let country = match (&gateway, gateway_container) {
        (Reach::Address(_), Some(container)) => check.country(container, echo).await,
        _ => None,
    };
    let note = match &gateway {
        Reach::Address(ip) => Some(labelled(ip, country)),
        _ => None,
    };

    let held = check
        .killswitch_held(gateway_container, client_container, echo, &client, deadline)
        .await;
    let mut findings = assemble(pair, &gateway, &client, note, killswitch_findings(&held));
    // A disagreement is reported rather than resolved: there is no basis to
    // prefer one stranger's account over another's, and a check that quietly
    // chose would be least trustworthy exactly when it mattered most.
    findings.extend(
        [&gateway_seen, &client_seen]
            .into_iter()
            .filter_map(Seen::said)
            .map(disagreeing),
    );
    findings.push(port_forward);
    findings.extend(mismatch);
    findings
}
