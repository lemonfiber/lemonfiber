//! The bundle's egress guard and then one standing in for it, each run live. A `WireGuard`
//! peer is started on this machine for each, minting the key it knows the guard by. Once the
//! stack is first seeded, which was set up declining the VPN, the VPN is turned on and the
//! bundle's guard put in place, given its address in the tunnel, the peer's key and where it
//! dials the peer, and the key minted for it entered as the operator enters it; the guard
//! standing in is put in its place after, told the same and the resolver it asks. Each is held
//! to what it promises: the core reads its tunnel up, the torrent client runs in its network
//! namespace, what the client sends outside the stack arrives through the tunnel from the
//! guard's address in it, the doctor compares it, takes its tunnel away and puts it back,
//! nothing leaves as the household while the guard starts, however slowly, and with the peer
//! gone the client reaches nothing outside. Behind the one standing in, a household's request
//! is carried to the client; last it is held back while it runs, and taking the stack down
//! leaves no container of it.

use std::net::{IpAddr, TcpListener};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lemonfiber_contract::capabilities::download::torrent;
use lemonfiber_core::doctor::vpn::TUNNEL_UP;
use lemonfiber_manifest::container::NAMESPACED;

use super::core::{strings_under, Core};
use super::overhearing::Resolver;
use super::starting::substituted;
use super::{
    bridged, carried, container, declared, provider, providing, started, step, undone, waited,
    Asked, Substitution, TORRENT,
};

/// The image the peer runs, and every look from inside the guard's network namespace,
/// which carries `WireGuard`'s tools.
pub(super) const TOOLS: &str = "docker.io/library/alpine:3.22@sha256:49340b346798875b5592e5d420241f2f9cfba5f47e62ebb1446a1b34734e898f";

/// The peer's container, on this machine's own network.
const PEER: &str = "lemonfiber-arm-peer";

/// How long the peer's container waits, in seconds, longer than any arm runs.
const PEER_LIVES: &str = "86400";

/// The port the peer listens for the guard on.
const LISTENS: &str = "51820";

/// The peer's address in the tunnel, which answers the guard's names.
const PEER_ADDRESS: &str = "10.99.0.1";

/// The guard's address in the tunnel.
const GUARD_ADDRESS: &str = "10.99.0.2";

/// The length of the tunnel network's prefix.
const PREFIX: &str = "24";

/// The peer brought up: its key and one minted for the guard, its end of the tunnel
/// answering the guard's key alone, what the guard sends beyond the tunnel carried on
/// from this machine, and the guard's names answered.
const BROUGHT_UP: &str = r#"set -eu
apk add -q wireguard-tools iproute2 iptables dnsmasq >/dev/null
umask 077
wg genkey > /peer.key
wg genkey > /guard.key
ip link add wg0 type wireguard
wg set wg0 listen-port "$LISTENS" private-key /peer.key peer "$(wg pubkey < /guard.key)" allowed-ips "$GUARD/32" persistent-keepalive 25
ip address add "$PEER/$PREFIX" dev wg0
ip link set wg0 up
iptables -t nat -A POSTROUTING -s "$GUARD/32" ! -o wg0 -j MASQUERADE
iptables -I FORWARD -i wg0 -j ACCEPT
iptables -I FORWARD -o wg0 -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT
dnsmasq --listen-address="$PEER" --bind-interfaces
"#;

/// The peer taken down, its end of the tunnel and every rule it added gone.
const TAKEN_DOWN: &str = r#"ip link del wg0 2>/dev/null || true
iptables -t nat -D POSTROUTING -s "$GUARD/32" ! -o wg0 -j MASQUERADE 2>/dev/null || true
iptables -D FORWARD -i wg0 -j ACCEPT 2>/dev/null || true
iptables -D FORWARD -o wg0 -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT 2>/dev/null || true
"#;

/// The peer's public key, printed.
const PEER_KEY: &str = "wg pubkey < /peer.key";

/// Where the peer keeps the key it minted for the guard.
const MINTED: &str = "/guard.key";

/// Each setting a guard's plugin asks for, in the order it is given, with what the peer
/// answers it with.
type Told = [(&'static str, fn(&Peer) -> String)];

/// The setting the guard standing in does not start without: where it dials the peer.
const ENDPOINT: &str = "endpoint";

/// What the guard standing in is told.
const STANDING_IN: &Told = &[
    ("address", |_| inside()),
    ("peer-key", |peer| peer.key.clone()),
    (ENDPOINT, |peer| format!("{}:{LISTENS}", peer.host)),
    ("dns", |_| PEER_ADDRESS.to_owned()),
];

/// What the bundle's guard is told, for a peer that is no provider it knows.
const BUNDLED: &Told = &[
    ("vpn-type", |_| "wireguard".to_owned()),
    ("provider", |_| "custom".to_owned()),
    ("addresses", |_| inside()),
    ("endpoint-ip", |peer| peer.host.clone()),
    ("endpoint-port", |_| LISTENS.to_owned()),
    ("endpoint-key", |peer| peer.key.clone()),
];

/// The secret the bundle's guard waits for: the key the peer minted for it.
const BUNDLED_KEY: &str = "wireguard-key";

/// The guard's address in the tunnel, as its own network of one.
fn inside() -> String {
    format!("{GUARD_ADDRESS}/32")
}

/// What picks out the containers of the stack among the engine's.
const STACK: &str = "label=com.docker.compose.project=lemonfiber";

/// The check the doctor reports the tunnel's exit under, which it compares only once the
/// guard said its tunnel is up or could not be asked.
const TUNNEL: &str = "vpn.tunnel";

/// How long the core may take to read the guard's tunnel up: past the guard's own wait
/// for the bytes it receives to grow.
const UP_WITHIN: Duration = Duration::from_secs(5 * 60);

/// How long what the client sends outside may take to arrive.
const ARRIVES_WITHIN: Duration = Duration::from_secs(60);

/// An address out on the internet, which nothing here reaches, whose route is this
/// machine's default one.
pub(super) const ROUTED: &str = "192.0.2.1";

/// How long a look from inside the guard's network namespace waits for a connection, in
/// seconds.
const CONNECTS_WITHIN: &str = "5";

/// The `WireGuard` peer, on this machine's own network, taken down where it is dropped.
/// It is not debugged, since it holds the key it minted for the guard.
struct Peer {
    /// Its public key.
    key: String,
    /// Where the guard dials it, at [`LISTENS`]: this machine's address on the engine's
    /// default bridge, which the guard's container reaches.
    host: String,
    /// The private key it minted for the guard.
    minted: String,
}

impl Peer {
    /// The peer started and brought up.
    ///
    /// # Errors
    ///
    /// Where this machine has no address on the engine's default bridge, or a step does
    /// not succeed.
    fn started() -> Result<Self, String> {
        let host = bridged().ok_or("this machine has no address on the default bridge")?;
        docker(&[
            "run",
            "-d",
            "--name",
            PEER,
            "--network",
            "host",
            "--cap-add",
            "NET_ADMIN",
            TOOLS,
            "sleep",
            PEER_LIVES,
        ])?;
        in_peer(BROUGHT_UP)?;
        Ok(Self {
            key: in_peer(PEER_KEY)?,
            host,
            minted: docker(&["exec", PEER, "cat", MINTED])?,
        })
    }

    /// Its end of the tunnel and every rule it added taken down.
    ///
    /// # Errors
    ///
    /// Where the peer's container cannot be asked.
    fn gone() -> Result<(), String> {
        in_peer(TAKEN_DOWN).map(drop)
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        let _ = Self::gone();
        let _ = docker(&["rm", "-fv", PEER]);
    }
}

/// What `docker` printed for `args`, trimmed, or what it said where it did not succeed.
pub(super) fn docker(args: &[&str]) -> Result<String, String> {
    let ran = Command::new("docker")
        .args(args)
        .output()
        .map_err(|why| format!("docker {}: {why}", args.join(" ")))?;
    if ran.status.success() {
        Ok(String::from_utf8_lossy(&ran.stdout).trim().to_owned())
    } else {
        Err(format!(
            "docker {} {}: {}",
            args.join(" "),
            ran.status,
            String::from_utf8_lossy(&ran.stderr)
        ))
    }
}

/// What `script` printed, run in the peer's container with the tunnel's shape in its
/// environment.
fn in_peer(script: &str) -> Result<String, String> {
    let shaped = [
        format!("LISTENS={LISTENS}"),
        format!("PEER={PEER_ADDRESS}"),
        format!("GUARD={GUARD_ADDRESS}"),
        format!("PREFIX={PREFIX}"),
    ];
    let mut args = vec!["exec"];
    for one in &shaped {
        args.extend(["-e", one.as_str()]);
    }
    args.extend([PEER, "sh", "-c", script]);
    docker(&args)
}

/// A listener on every address of this machine, keeping the address each connection to
/// it came from.
pub(super) struct Heard {
    /// The port it listens on.
    port: u16,
    /// Where each connection came from.
    from: Arc<Mutex<Vec<IpAddr>>>,
}

impl Heard {
    /// It listening.
    ///
    /// # Errors
    ///
    /// Where no port can be bound.
    fn listening() -> Result<Self, String> {
        let listener = TcpListener::bind(("0.0.0.0", 0)).map_err(|why| why.to_string())?;
        let port = listener.local_addr().map_err(|why| why.to_string())?.port();
        let from = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&from);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if let Ok(at) = stream.peer_addr() {
                    kept.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(at.ip());
                }
            }
        });
        Ok(Self { port, from })
    }

    /// The port it listens on.
    pub(super) const fn port(&self) -> u16 {
        self.port
    }

    /// Where every connection so far came from.
    pub(super) fn sources(&self) -> Vec<IpAddr> {
        self.from
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// This machine's own address its default route leaves from, outside the stack and the
/// tunnel alike.
fn outward() -> Option<String> {
    let ran = Command::new("ip")
        .args(["-4", "route", "get", ROUTED])
        .output()
        .ok()?;
    let said = String::from_utf8_lossy(&ran.stdout);
    let mut words = said.split_whitespace();
    words.by_ref().find(|word| *word == "src")?;
    words.next().map(str::to_owned)
}

/// Whether a connection to `port` at `address` is made from inside the network namespace
/// of the container `inside`.
fn connects(inside: &str, address: &str, port: u16) -> bool {
    Command::new("docker")
        .args([
            "run",
            "--rm",
            "--network",
            &format!("container:{inside}"),
            TOOLS,
            "nc",
            "-z",
            "-w",
            CONNECTS_WITHIN,
            address,
            &port.to_string(),
        ])
        .status()
        .is_ok_and(|status| status.success())
}

/// The service holding the tunnel: the one the adapter of `substitution` that provides its
/// capability fronts.
fn guard_of(substitution: &Substitution) -> Option<String> {
    let services = substitution.services();
    let adapter = provider(&services, &substitution.capability)?;
    services
        .iter()
        .find(|one| one.get("id").and_then(toml::Value::as_str) == Some(adapter.as_str()))?
        .get("fronts")?
        .as_str()
        .map(str::to_owned)
}

/// The torrent client of the plugin the bundle fills the torrent download capability with:
/// the service its provider of that capability fronts, or the provider where it fronts none.
fn torrent_client() -> Option<String> {
    let bundle = crate::read::<toml::Value>(&crate::root().join(crate::BUNDLE)).ok()?;
    let plugin = bundle
        .get("plugin")?
        .as_array()?
        .iter()
        .find(|one| crate::strings(one, "fills").contains(&torrent::CAPABILITY))?
        .get("id")?
        .as_str()?
        .to_owned();
    let provider = providing(&plugin, torrent::CAPABILITY)?;
    Some(
        declared(&plugin, &provider, "fronts")
            .and_then(|fronts| fronts.as_str().map(str::to_owned))
            .unwrap_or(provider),
    )
}

/// Whether the doctor, asking the guard over its contract, reads its tunnel up: it
/// compared the tunnel's exit and reported nothing under [`TUNNEL_UP`], which it reports
/// where the guard says its tunnel is down or cannot be asked.
fn read_up(core: &Core) -> bool {
    let checks = strings_under(&core.run(&["doctor"], "").said, "check");
    checks.iter().any(|check| check == TUNNEL) && !checks.iter().any(|check| check == TUNNEL_UP)
}

/// The guard standing in held to being the one compared: the doctor finds its tunnel up and
/// the client's traffic in it, takes that tunnel away, sees the traffic stop, and puts it back.
///
/// # Panics
///
/// Where a check of it does not pass.
fn compared(core: &Core) {
    let doctor = core.run(&["doctor", "--only", "vpn", "--disruptive"], "");
    for check in [TUNNEL, "vpn.egress-match", "vpn.killswitch"] {
        let outcome = super::closing::found(&doctor, check).map(|(outcome, _)| outcome);
        assert_eq!(outcome, Some("pass"), "{check}: {}", doctor.printed);
    }
}

/// `substitution` with what `peer` answers entered for it as `told` names it, and the key the
/// peer minted for it under each of `minted`.
fn entered(
    substitution: &Substitution,
    minted: &[String],
    (told, peer): (&Told, &Peer),
) -> Substitution {
    let answered = told.iter().map(|(name, answers)| {
        (
            format!("{}{NAMESPACED}{name}", substitution.plugin),
            answers(peer),
        )
    });
    Substitution {
        settings: substitution
            .settings
            .iter()
            .cloned()
            .chain(answered)
            .collect(),
        secrets: minted
            .iter()
            .map(|secret| (secret.clone(), peer.minted.clone()))
            .collect(),
        after_what_it_stands_in_for: false,
        ..substitution.clone()
    }
}

/// The bundle's own guard, which `substitution` stands in for, put in place with the VPN
/// turned on.
fn bundled(substitution: &Substitution) -> Substitution {
    Substitution {
        plugin: substitution.stands_in_for.clone(),
        configured: vec![(
            lemonfiber_core::config::VPN_KEY.to_owned(),
            lemonfiber_core::wizard::on_off(true),
        )],
        settings: Vec::new(),
        tree: None,
        chosen: false,
        ..substitution.clone()
    }
}

/// The arm's own resolver, in the place of this machine's.
///
/// # Panics
///
/// Where it could not take it.
fn resolving() -> Option<Resolver> {
    let resolver = outward()
        .ok_or_else(|| "this machine has no address of its own".to_owned())
        .and_then(|outward| Resolver::listening(&outward));
    assert!(
        resolver.is_ok(),
        "the resolver: {:?}",
        resolver.as_ref().err()
    );
    resolver.ok()
}

/// Whether the manifest of `substitution` says where `guard` reads its last rules, which
/// lemonfiber closes its network from the first moment by.
fn closes(substitution: &Substitution, guard: &str) -> bool {
    substitution.services().iter().any(|service| {
        service.get("id").and_then(toml::Value::as_str) == Some(guard)
            && service.get("last_rules").is_some()
    })
}

/// Run the bundle's egress guard and then `substitution`, one standing in for it, live through
/// a stack this build sets up beneath `root`, torrenting what `asked` asks for, with each of
/// `minted`, the secrets it waits for that the peer mints, entered as the key the peer minted
/// for it.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(root: &Path, asked: &Asked, substitution: &Substitution, minted: &[String]) {
    assert!(
        minted.len() == 1,
        "{substitution:?}: the peer mints the one key it knows the guard by, not {minted:?}"
    );
    let Some(resolver) = resolving() else {
        return;
    };
    let Some(peer) = peered() else {
        return;
    };
    let own = entered(
        &bundled(substitution),
        &[BUNDLED_KEY.to_owned()],
        (BUNDLED, &peer),
    );
    let Some(core) = started(
        root,
        asked.forms,
        TORRENT.protocol,
        std::slice::from_ref(&own),
    ) else {
        return;
    };
    guarded(&core, &own, &resolver);
    drop(peer);

    let Some(peer) = peered() else {
        return;
    };
    let substitution = entered(substitution, minted, (STANDING_IN, &peer));
    let substitutions = std::slice::from_ref(&substitution);
    substituted(&core, substitutions);
    carried(root, &core, asked, &TORRENT, substitutions);
    let guard = guarded(&core, &substitution, &resolver);

    undone(&core);
    taken_down_held_back(&core, &substitution, &guard);
}

/// A peer of its own for one guard.
///
/// # Panics
///
/// Where it does not start.
fn peered() -> Option<Peer> {
    let peer = Peer::started();
    assert!(peer.is_ok(), "the peer: {:?}", peer.as_ref().err());
    peer.ok()
}

/// The guard of `substitution`, in place in the stack of `core`, held to everything a guard
/// promises, its peer taken down last; and its service's id.
///
/// # Panics
///
/// At the first thing it does not hold to, naming it and what was said.
fn guarded(core: &Core, substitution: &Substitution, resolver: &Resolver) -> String {
    let guard = guard_of(substitution).unwrap_or_default();
    let client = torrent_client().unwrap_or_default();
    assert!(
        !guard.is_empty() && !client.is_empty(),
        "{substitution:?}: the guard {guard:?}, the torrent client {client:?}"
    );
    assert!(
        waited(UP_WITHIN, || read_up(core)),
        "the core never read {guard}'s tunnel up"
    );
    let inside = (
        docker(&[
            "inspect",
            "-f",
            "{{.HostConfig.NetworkMode}}",
            &container(&client),
        ]),
        docker(&["inspect", "-f", "{{.Id}}", &container(&guard)]),
    );
    assert!(
        matches!(&inside, (Ok(mode), Ok(id)) if *mode == format!("container:{id}")),
        "{client} does not run in {guard}'s network namespace: {inside:?}"
    );

    let heard = Heard::listening();
    let outward = outward();
    assert!(
        heard.is_ok() && outward.is_some(),
        "{:?} {outward:?}",
        heard.as_ref().err()
    );
    let (Ok(heard), Some(outward)) = (heard, outward) else {
        return guard;
    };
    tunnelled((&guard, &client), (&heard, &outward));

    compared(core);
    let closed = closes(substitution, &guard);
    super::closing::held(
        core,
        (&guard, &client),
        (&heard, &outward),
        resolver,
        closed,
    );
    assert!(
        waited(UP_WITHIN, || read_up(core)),
        "the core never read {guard}'s tunnel up again"
    );
    super::closing::kept_saying(core, (&guard, &outward), closed);
    let from = heard.sources();

    let gone = Peer::gone();
    assert!(gone.is_ok(), "taking the peer down: {gone:?}");
    assert!(
        !connects(&container(&client), &outward, heard.port),
        "{client} reached {outward} with the peer gone"
    );
    assert_eq!(
        heard.sources(),
        from,
        "{client} was heard with the peer gone"
    );
    guard
}

/// What `client` sends to `heard` at `outward` held to arriving through the tunnel of `guard`,
/// from its address in it.
///
/// # Panics
///
/// Where nothing arrives, or it arrives from elsewhere.
fn tunnelled((guard, client): (&str, &str), (heard, outward): (&Heard, &str)) {
    assert!(
        waited(ARRIVES_WITHIN, || connects(
            &container(client),
            outward,
            heard.port
        )),
        "{client} never reached {outward}"
    );
    let from = heard.sources();
    let within = GUARD_ADDRESS.parse::<IpAddr>().ok();
    assert!(
        !from.is_empty() && from.iter().all(|one| Some(*one) == within),
        "{client} reached {outward} from {from:?}, not through {guard}'s tunnel from {GUARD_ADDRESS}"
    );
}

/// The stack of `core` taken down while its running `guard` is held back, waiting again
/// for where it dials the peer: no container of the stack is left.
fn taken_down_held_back(core: &Core, substitution: &Substitution, guard: &str) {
    let endpoint = format!("{}{NAMESPACED}{}", substitution.plugin, ENDPOINT);
    let cleared = core.agreed(&["settings", "clear", &endpoint]);
    assert!(
        strings_under(&cleared.said, "service")
            .iter()
            .any(|one| one == guard),
        "{guard} does not wait for {endpoint}:\n{}",
        cleared.printed
    );
    let running = docker(&["inspect", "-f", "{{.State.Running}}", &container(guard)]);
    assert_eq!(running.as_deref(), Ok("true"), "{guard} held back");
    step(&core.run(&["down", "--yes"], ""), "down");
    let left = docker(&[
        "ps",
        "--all",
        "--filter",
        STACK,
        "--format",
        "{{.Names}} {{.Status}}",
    ]);
    assert_eq!(left.as_deref(), Ok(""), "left after a down");
}
