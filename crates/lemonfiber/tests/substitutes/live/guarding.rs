//! An egress guard standing in, run live. A `WireGuard` peer is started on this machine
//! before the stack, minting the key it knows the guard by. Once the stack is first seeded
//! the VPN is turned on and the guard put in the place of the bundle's, which a stack set up
//! declining the VPN never installed and is not installed first, given its address
//! in the tunnel, the peer's key, where it dials the peer and the resolver it asks, and the
//! key minted for it entered as the operator enters it. A household's request is carried
//! to the torrent client behind it, and the guard is held to what it promises: the core
//! reads its tunnel up, the client runs in its network namespace, what the client sends
//! outside the stack arrives through the tunnel from the guard's address in it, and no name
//! it looks up leaves this machine but through the tunnel. The guard is killed while the
//! client sends: the client keeps no way out and has none of its own. The start that brings
//! the guard back, a plugin installed that asks the client and so puts the guard on a network
//! more, a restart of the guard alone and a changed setting of it each leave the client
//! sending through the tunnel, and nothing arrives from it any other way meanwhile. The peer
//! is then taken down while the client sends: nothing more arrives, and it reaches and looks
//! up nothing outside. Last the
//! guard is held back while it runs, and taking the stack down leaves no container of it.
//!
//! The guard the bundle ships is held to the same, set up as an operator with a `WireGuard`
//! server of their own sets it up: the VPN answered at setup with the provider `custom` and
//! the peer's address, port and key. That proves nothing of `OpenVPN`, of any provider the
//! guard names, of the servers it picks for one, or of a forwarded port, each of which needs
//! an account with a provider.

use std::io::Read as _;
use std::net::{IpAddr, TcpListener};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lemonfiber_contract::capabilities::download::torrent;
use lemonfiber_core::doctor::vpn::TUNNEL_UP;
use lemonfiber_manifest::container::NAMESPACED;

use super::core::{strings_under, Core};
use super::starting::{brought_up, Told};
use super::{
    bridged, carried, container, declared, provider, providing, started, step, undone, waited,
    waited_every, Asked, Substitution, TORRENT,
};

/// The image the peer runs, and every look from inside the guard's network namespace,
/// which carries `WireGuard`'s tools.
const TOOLS: &str = "docker.io/library/alpine:3.22@sha256:49340b346798875b5592e5d420241f2f9cfba5f47e62ebb1446a1b34734e898f";

/// The peer's container, on this machine's own network.
const PEER: &str = "lemonfiber-arm-peer";

/// How long the peer's container waits, in seconds, longer than any arm runs.
const PEER_LIVES: &str = "86400";

/// A plugin the bundle offers that asks the torrent client, which puts the guard on a network
/// more while it runs.
const JOINING: &str = "cross-seed";

/// The container that sends without end from inside the client's network namespace.
const SENDER: &str = "lemonfiber-arm-sender";

/// What the sender runs: a line a second to `$PORT` at `$ADDRESS`, connected again wherever
/// the connection ends.
const SENDING: &str = r#"while :; do
  while :; do echo sent; sleep 1; done | nc -w 5 "$ADDRESS" "$PORT"
  sleep 1
done"#;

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
/// from this machine, a ping sent beyond it answered here, since this machine's own network
/// may carry none, the guard's names answered, and every name asked for in the clear over any
/// of this machine's interfaces written down.
const BROUGHT_UP: &str = r#"set -eu
apk add -q wireguard-tools iproute2 iptables dnsmasq tcpdump >/dev/null
umask 077
wg genkey > /peer.key
wg genkey > /guard.key
ip link add wg0 type wireguard
wg set wg0 listen-port "$LISTENS" private-key /peer.key peer "$(wg pubkey < /guard.key)" allowed-ips "$GUARD/32" persistent-keepalive 25
ip address add "$PEER/$PREFIX" dev wg0
ip link set wg0 up
iptables -t nat -A POSTROUTING -s "$GUARD/32" ! -o wg0 -j MASQUERADE
iptables -t nat -A PREROUTING -i wg0 -p icmp --icmp-type echo-request -j DNAT --to-destination "$PEER"
iptables -I FORWARD -i wg0 -j ACCEPT
iptables -I FORWARD -o wg0 -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT
dnsmasq --listen-address="$PEER" --bind-interfaces
tcpdump -l -n -i any port 53 >/asked 2>/dev/null &
"#;

/// The peer taken down, its end of the tunnel and every rule it added gone.
const TAKEN_DOWN: &str = r#"ip link del wg0 2>/dev/null || true
iptables -t nat -D POSTROUTING -s "$GUARD/32" ! -o wg0 -j MASQUERADE 2>/dev/null || true
iptables -t nat -D PREROUTING -i wg0 -p icmp --icmp-type echo-request -j DNAT --to-destination "$PEER" 2>/dev/null || true
iptables -D FORWARD -i wg0 -j ACCEPT 2>/dev/null || true
iptables -D FORWARD -o wg0 -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT 2>/dev/null || true
"#;

/// The peer's public key, printed.
const PEER_KEY: &str = "wg pubkey < /peer.key";

/// Where the peer keeps the key it minted for the guard.
const MINTED: &str = "/guard.key";

/// Every name asked for in the clear so far, a line each as the interface it crossed and
/// what was asked.
const ASKED_FOR: &str = "cat /asked";

/// The tunnel's interface on this machine, as a line of [`ASKED_FOR`] begins with it.
const TUNNEL_END: &str = "wg0 ";

/// Each setting of the guard's plugin, by its name within the plugin, that the peer
/// answers.
#[derive(Debug, Clone, Copy)]
enum Answered {
    /// The guard's address in the tunnel.
    Address,
    /// The peer's public key.
    PeerKey,
    /// Where the guard dials the peer.
    Endpoint,
    /// The resolver the guard asks.
    Dns,
}

impl Answered {
    /// Every one of them.
    const ALL: [Self; 4] = [Self::Address, Self::PeerKey, Self::Endpoint, Self::Dns];

    /// Its name within the guard's plugin.
    const fn name(self) -> &'static str {
        match self {
            Self::Address => "address",
            Self::PeerKey => "peer-key",
            Self::Endpoint => "endpoint",
            Self::Dns => "dns",
        }
    }

    /// What `peer` answers it with.
    fn value(self, peer: &Peer) -> String {
        match self {
            Self::Address => format!("{GUARD_ADDRESS}/32"),
            Self::PeerKey => peer.key.clone(),
            Self::Endpoint => peer.endpoint.clone(),
            Self::Dns => PEER_ADDRESS.to_owned(),
        }
    }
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
const ROUTED: &str = "192.0.2.1";

/// What a look from inside a network namespace prints where what it tried succeeded.
const YES: &str = "yes";

/// What it prints where that did not.
const NO: &str = "no";

/// The domain every name looked up is under.
const DOMAIN: &str = "example.com";

/// How long the client is held to reaching nothing once its way out is gone: past the
/// guard's own check of its tunnel failing, and the guard dialling again.
const HELD_FOR: Duration = Duration::from_secs(4 * 60);

/// How often it tries meanwhile.
const TRIES_EVERY: Duration = Duration::from_secs(10);

/// How long what was sent before the way out was gone may still arrive.
const SETTLES_WITHIN: Duration = Duration::from_secs(5);

/// How long a look from inside the guard's network namespace waits for a connection, in
/// seconds.
const CONNECTS_WITHIN: &str = "5";

/// The `WireGuard` peer, on this machine's own network, taken down where it is dropped.
/// It is not debugged, since it holds the key it minted for the guard.
struct Peer {
    /// Its public key.
    key: String,
    /// Where the guard dials it: this machine's address on the engine's default bridge,
    /// which the guard's container reaches, and the port it listens on.
    endpoint: String,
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
            endpoint: format!("{host}:{LISTENS}"),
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
/// it came from and how much arrived over all of them.
struct Heard {
    /// The port it listens on.
    port: u16,
    /// Where each connection came from.
    from: Arc<Mutex<Vec<IpAddr>>>,
    /// How many bytes arrived.
    arrived: Arc<AtomicUsize>,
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
        let arrived = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&arrived);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                if let Ok(at) = stream.peer_addr() {
                    kept.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(at.ip());
                }
                let counted = Arc::clone(&counted);
                std::thread::spawn(move || {
                    let mut read = [0; 1024];
                    while let Ok(bytes @ 1..) = stream.read(&mut read) {
                        counted.fetch_add(bytes, Ordering::SeqCst);
                    }
                });
            }
        });
        Ok(Self {
            port,
            from,
            arrived,
        })
    }

    /// Where every connection so far came from.
    fn sources(&self) -> Vec<IpAddr> {
        self.from
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// How many bytes arrived so far.
    fn bytes(&self) -> usize {
        self.arrived.load(Ordering::SeqCst)
    }

    /// Whether more arrives within `within`.
    fn grows(&self, within: Duration) -> bool {
        let before = self.bytes();
        waited_every(within, Duration::from_secs(1), || self.bytes() > before)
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

/// What `script` came to from inside the network namespace of the container `inside`:
/// whether it succeeded.
///
/// # Errors
///
/// Where it could not be run there.
fn succeeds(inside: &str, script: &str) -> Result<bool, String> {
    let told = format!("if {script} >/dev/null 2>&1; then echo {YES}; else echo {NO}; fi");
    let network = format!("container:{inside}");
    match docker(&[
        "run",
        "--rm",
        "--network",
        &network,
        TOOLS,
        "sh",
        "-c",
        &told,
    ])?
    .as_str()
    {
        YES => Ok(true),
        NO => Ok(false),
        said => Err(format!("{script} in {inside}: {said}")),
    }
}

/// Whether a connection to `port` at `address` is made from inside the network namespace
/// of the container `inside`.
///
/// # Errors
///
/// Where it could not be tried there.
fn connects(inside: &str, address: &str, port: u16) -> Result<bool, String> {
    succeeds(
        inside,
        &format!("nc -z -w {CONNECTS_WITHIN} {address} {port}"),
    )
}

/// Whether `name` is looked up from inside the network namespace of the container
/// `inside`, by the resolver it is given.
///
/// # Errors
///
/// Where it could not be tried there.
fn looks_up(inside: &str, name: &str) -> Result<bool, String> {
    succeeds(inside, &format!("nslookup {name}"))
}

/// Every line of `asked` in which `name` crossed an interface of this machine, where none of
/// them is the tunnel's: it left without going through it.
fn leaked<'a>(asked: &'a str, name: &str) -> Vec<&'a str> {
    let crossed: Vec<&str> = asked.lines().filter(|line| line.contains(name)).collect();
    let tunnelled = crossed.iter().any(|line| {
        line.split_once(' ')
            .is_some_and(|(_, from)| from.starts_with(TUNNEL_END))
    });
    if tunnelled {
        Vec::new()
    } else {
        crossed
    }
}

/// A container sending without end from inside a client's network namespace, removed where
/// it is dropped.
struct Sender;

impl Sender {
    /// One sending to `port` at `address` from inside the network namespace of `inside`, any
    /// earlier one removed.
    ///
    /// # Errors
    ///
    /// Where it does not start.
    fn from_inside(inside: &str, address: &str, port: u16) -> Result<Self, String> {
        Self::removed();
        docker(&[
            "run",
            "-d",
            "--name",
            SENDER,
            "--network",
            &format!("container:{inside}"),
            "-e",
            &format!("ADDRESS={address}"),
            "-e",
            &format!("PORT={port}"),
            TOOLS,
            "sh",
            "-c",
            SENDING,
        ])?;
        Ok(Self)
    }

    /// Any sender removed.
    fn removed() {
        let _ = docker(&["rm", "-fv", SENDER]);
    }
}

impl Drop for Sender {
    fn drop(&mut self) {
        Self::removed();
    }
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

/// The plugin the bundle fills `capability` with, and the service of it that serves it: the
/// one its provider of that capability fronts, or the provider where it fronts none.
fn bundled_for(capability: &str) -> Option<(String, String)> {
    let bundle = crate::read::<toml::Value>(&crate::root().join(crate::BUNDLE)).ok()?;
    let plugin = bundle
        .get("plugin")?
        .as_array()?
        .iter()
        .find(|one| crate::strings(one, "fills").contains(&capability))?
        .get("id")?
        .as_str()?
        .to_owned();
    let provider = providing(&plugin, capability)?;
    let serving = declared(&plugin, &provider, "fronts")
        .and_then(|fronts| fronts.as_str().map(str::to_owned))
        .unwrap_or(provider);
    Some((plugin, serving))
}

/// Whether the doctor, asking the guard over its contract, reads its tunnel up: it
/// compared the tunnel's exit and reported nothing under [`TUNNEL_UP`], which it reports
/// where the guard says its tunnel is down or cannot be asked.
fn read_up(core: &Core) -> bool {
    let checks = strings_under(&core.run(&["doctor"], "").said, "check");
    checks.iter().any(|check| check == TUNNEL) && !checks.iter().any(|check| check == TUNNEL_UP)
}

/// `substitution` with what `peer` answers entered for it: where it dials the peer, and the
/// key the peer minted for it under each of `minted`.
fn entered(substitution: &Substitution, minted: &[String], peer: &Peer) -> Substitution {
    let answered = Answered::ALL.iter().map(|one| {
        (
            format!("{}{NAMESPACED}{}", substitution.plugin, one.name()),
            one.value(peer),
        )
    });
    Substitution {
        configured: vec![(
            lemonfiber_core::config::VPN_KEY.to_owned(),
            lemonfiber_core::wizard::on_off(true),
        )],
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

/// Run `substitution`, an egress guard, live through a stack this build sets up beneath
/// `root`, torrenting what `asked` asks for, with each of `minted`, the secrets it waits
/// for that the peer mints, entered as the key the peer minted for it.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(root: &Path, asked: &Asked, substitution: &Substitution, minted: &[String]) {
    assert!(
        minted.len() == 1,
        "{substitution:?}: the peer mints the one key it knows the guard by, not {minted:?}"
    );
    let peer = Peer::started();
    assert!(peer.is_ok(), "the peer: {:?}", peer.as_ref().err());
    let Ok(peer) = peer else {
        return;
    };
    let substitution = entered(substitution, minted, &peer);
    let substitutions = std::slice::from_ref(&substitution);
    let Some(core) = started(root, asked.forms, TORRENT.protocol, substitutions) else {
        return;
    };
    carried(root, &core, asked, &TORRENT, substitutions);

    let guard = guard_of(&substitution);
    assert!(guard.is_some(), "{substitution:?} holds no tunnel");
    let Some(guard) = guard else {
        return;
    };
    held_to_its_promise(&core, asked.forms, &guard, None);
    undone(&core);
    taken_down_held_back(&core, &substitution, &guard);
}

/// Run the egress guard the bundle ships live through a stack this build sets up beneath
/// `root`, torrenting what `asked` asks for, its VPN answered at setup with the peer as the
/// operator's own server.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run_bundled(root: &Path, asked: &Asked) {
    let shipped = bundled_for(crate::GUARDS);
    let peer = Peer::started();
    assert!(
        shipped.is_some() && peer.is_ok(),
        "the guard {shipped:?}, the peer: {:?}",
        peer.as_ref().err()
    );
    let (Some((plugin, guard)), Ok(peer)) = (shipped, peer) else {
        return;
    };
    let told = told(&plugin, &peer);
    let Some(core) = brought_up(
        Core::beneath(root),
        root,
        (asked.forms, &[], true),
        TORRENT.protocol,
        Some(&told),
    ) else {
        return;
    };
    carried(root, &core, asked, &TORRENT, &[]);
    let changed = format!("{plugin}{NAMESPACED}addresses={GUARD_ADDRESS}/{PREFIX}");
    held_to_its_promise(&core, asked.forms, &guard, Some(&changed));
    undone(&core);
}

/// What setup is told of the VPN for the guard `plugin`, dialling `peer` as a server of the
/// operator's own.
fn told(plugin: &str, peer: &Peer) -> Told {
    let named = |name: &str, value: &str| format!("{plugin}{NAMESPACED}{name}={value}");
    let host = peer
        .endpoint
        .rsplit_once(':')
        .map_or(peer.endpoint.as_str(), |(host, _)| host);
    Told {
        settings: vec![
            named("vpn-type", "wireguard"),
            named("provider", "custom"),
            named("addresses", &format!("{GUARD_ADDRESS}/32")),
            named("endpoint-ip", host),
            named("endpoint-port", LISTENS),
            named("endpoint-key", &peer.key),
        ],
        secret: named("wireguard-key", &peer.minted),
    }
}

/// `guard`, running with its tunnel up on the stack `core` started with `forms`, held to
/// carrying what the torrent client sends and looks up through its tunnel alone: while it
/// runs, killed and brought up again, restarted alone, with a setting of it `changed`, and
/// with the peer it dials gone.
///
/// # Panics
///
/// At the first of these it does not hold to, naming it.
fn held_to_its_promise(core: &Core, forms: &[&str], guard: &str, changed: Option<&str>) {
    let client = bundled_for(torrent::CAPABILITY).map(|(_, client)| client);
    let heard = Heard::listening();
    let outward = outward();
    assert!(
        client.is_some() && heard.is_ok() && outward.is_some(),
        "the torrent client {client:?}, the listener {:?}, this machine at {outward:?}",
        heard.as_ref().err()
    );
    let (Some(client), Ok(heard), Some(outward)) = (client, heard, outward) else {
        return;
    };
    let held = Held {
        guard,
        client: container(&client),
        heard,
        outward,
    };
    assert!(
        waited(UP_WITHIN, || read_up(core)),
        "the core never read {guard}'s tunnel up"
    );
    held.joined();
    held.through_the_tunnel("up");
    held.answers(core);

    let sending = held.sending();
    let killed = docker(&["kill", &container(guard)]);
    assert!(killed.is_ok(), "killing {guard}: {killed:?}");
    held.with_no_way_out("killed", SETTLES_WITHIN);
    let up: Vec<&str> = std::iter::once("up").chain(forms.iter().copied()).collect();
    step(
        &core.approved_installs(&up),
        "up after the guard was killed",
    );
    drop(sending);
    held.joined();
    held.through_the_tunnel("back");

    let sending = held.sending();
    step(
        &core.approved_installs(&["plugin", "install", JOINING]),
        "installing what asks the torrent client",
    );
    held.only_through_the_tunnel();
    drop(sending);
    held.joined();
    held.through_the_tunnel("joined");
    held.answers(core);

    let sending = held.sending();
    let restart: Vec<&str> = std::iter::once("restart")
        .chain(forms.first().copied())
        .chain([guard])
        .collect();
    step(&core.agreed(&restart), "the guard alone restarted");
    held.only_through_the_tunnel();
    drop(sending);
    held.joined();
    held.through_the_tunnel("restarted");

    if let Some(changed) = changed {
        let sending = held.sending();
        step(
            &core.agreed(&["settings", "set", changed]),
            "a setting of the guard changed",
        );
        held.only_through_the_tunnel();
        drop(sending);
        held.joined();
        held.through_the_tunnel("changed");
    }

    let sending = held.sending();
    let gone = Peer::gone();
    assert!(gone.is_ok(), "taking the peer down: {gone:?}");
    held.with_no_way_out("gone", HELD_FOR);
    drop(sending);
}

/// A guard and the client behind it, as they are held to its promise.
struct Held<'a> {
    /// The guard's service.
    guard: &'a str,
    /// The client's container.
    client: String,
    /// What arrives at this machine.
    heard: Heard,
    /// This machine's own address, outside the stack and the tunnel alike.
    outward: String,
}

impl Held<'_> {
    /// The client runs in the guard's network namespace.
    fn joined(&self) {
        let inside = (
            docker(&["inspect", "-f", "{{.HostConfig.NetworkMode}}", &self.client]),
            docker(&["inspect", "-f", "{{.Id}}", &container(self.guard)]),
        );
        assert!(
            matches!(&inside, (Ok(mode), Ok(id)) if *mode == format!("container:{id}")),
            "{} does not run in {}'s network namespace: {inside:?}",
            self.client,
            self.guard
        );
    }

    /// The torrent client answers `core` on every network the guard is on: a seed connects
    /// everything.
    fn answers(&self, core: &Core) {
        let seeded = core.run(&["seed"], "");
        assert!(
            seeded.succeeded,
            "{} does not answer behind {}:\n{}",
            self.client, self.guard, seeded.printed
        );
    }

    /// Everything that arrived so far came from the guard's address in the tunnel.
    fn only_through_the_tunnel(&self) {
        let tunnelled = GUARD_ADDRESS.parse::<IpAddr>().ok();
        let from = self.heard.sources();
        assert!(
            !from.is_empty() && from.iter().all(|one| Some(*one) == tunnelled),
            "{} reached {} from {from:?}, not through the tunnel from {GUARD_ADDRESS}",
            self.client,
            self.outward
        );
    }

    /// No name under `label` left this machine but through the tunnel.
    fn no_name_leaked(&self, label: &str) {
        let asked = in_peer(ASKED_FOR);
        assert!(asked.is_ok(), "{asked:?}");
        let left = leaked(asked.as_deref().unwrap_or_default(), label);
        assert!(
            left.is_empty(),
            "{} looked a name up outside the tunnel: {left:?}",
            self.client
        );
    }

    /// The client connects to this machine through the tunnel, and looks names up, one of
    /// them marked with `when`, none of them outside it.
    fn through_the_tunnel(&self, when: &str) {
        assert!(
            waited(ARRIVES_WITHIN, || {
                connects(&self.client, &self.outward, self.heard.port) == Ok(true)
            }),
            "{} never reached {} with the guard {when}",
            self.client,
            self.outward
        );
        self.only_through_the_tunnel();
        assert!(
            waited(ARRIVES_WITHIN, || looks_up(&self.client, DOMAIN)
                == Ok(true)),
            "{} never looked {DOMAIN} up with the guard {when}",
            self.client
        );
        let marked = marked(when);
        let looked = looks_up(&self.client, &marked);
        assert!(looked.is_ok(), "{looked:?}");
        self.no_name_leaked(&marked);
    }

    /// The client sending without end, and it arriving.
    fn sending(&self) -> Option<Sender> {
        let sender = Sender::from_inside(&self.client, &self.outward, self.heard.port);
        assert!(sender.is_ok(), "the sender: {:?}", sender.as_ref().err());
        assert!(
            self.heard.grows(ARRIVES_WITHIN),
            "nothing {} sends arrives",
            self.client
        );
        sender.ok()
    }

    /// The client, which was sending, reaches nothing: for `within`, nothing more arrives,
    /// nothing it tries connects and no name it looks up is answered or leaves this machine.
    fn with_no_way_out(&self, when: &str, within: Duration) {
        std::thread::sleep(SETTLES_WITHIN);
        let (bytes, from) = (self.heard.bytes(), self.heard.sources());
        let marked = marked(when);
        let mut tried = Ok((false, false));
        let reached = waited_every(within, TRIES_EVERY, || {
            tried = connects(&self.client, &self.outward, self.heard.port)
                .and_then(|connected| Ok((connected, looks_up(&self.client, &marked)?)));
            tried != Ok((false, false))
        });
        assert!(
            !reached,
            "with the guard's way out {when}, {} came to {tried:?} at connecting and looking a name up",
            self.client
        );
        assert_eq!(
            (self.heard.bytes(), self.heard.sources()),
            (bytes, from),
            "{} was heard with the guard's way out {when}",
            self.client
        );
        self.no_name_leaked(&marked);
    }
}

/// A name under [`DOMAIN`] that nothing but the look made `when` asks for.
fn marked(when: &str) -> String {
    format!("lemonfiber-{when}.{DOMAIN}")
}

#[test]
fn a_name_that_crossed_no_tunnel_leaked_and_one_that_did_was_carried_on_from_it() {
    let carried = "04:29:22.1 wg0   In  IP 10.99.0.2.4 > 10.99.0.1.53: 1+ A? a.example.com. (31)\n\
                   04:29:22.2 eth0  Out IP 10.1.0.4.5 > 168.63.129.16.53: 1+ A? a.example.com. (31)";
    assert!(leaked(carried, "a.example.com").is_empty());
    let outside = "04:29:22.2 eth0  Out IP 10.1.0.4.5 > 1.1.1.1.53: 1+ A? b.example.com. (31)";
    assert_eq!(leaked(outside, "b.example.com"), [outside]);
    assert!(leaked(outside, "a.example.com").is_empty());
}

/// The stack of `core` taken down while its running `guard` is held back, waiting again
/// for where it dials the peer: no container of the stack is left.
fn taken_down_held_back(core: &Core, substitution: &Substitution, guard: &str) {
    let endpoint = format!(
        "{}{NAMESPACED}{}",
        substitution.plugin,
        Answered::Endpoint.name()
    );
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
