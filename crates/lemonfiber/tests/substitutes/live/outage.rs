//! What is behind a VPN guard held to having no way out but the tunnel while something in the
//! client's network sends without end: with the guard killed, which the engine leaves down,
//! until the stack is started again; with the guard alone restarted, a setting of it changed
//! and a plugin that asks the client installed and removed, each of which puts another
//! container in its place; and with the peer it dials gone, past its own check of the tunnel
//! failing and its dialling again.
//!
//! Two containers send from there: one connects anew each time and asks for names, and one holds
//! a single connection open throughout. A guard that crashes, which the engine starts again by
//! itself, is not among these.

use std::time::Duration;

use super::closing::{asking, beside, ASKING};
use super::core::{uninstalled, Core, Ran};
use super::guarding::{
    docker, joined, read_up, tunnelled, Heard, ARRIVES_WITHIN, ROUTED, TOOLS, UP_WITHIN,
};
use super::leaving::Leaving;
use super::overhearing::{Resolver, ANSWERED, BENEATH};
use super::{container, step, waited, waited_every};

/// A plugin the bundle offers that asks the torrent client, which puts the guard on a network
/// more while it is installed.
const JOINING: &str = "cross-seed";

/// How long what was sent before the way out was gone may still arrive.
const SETTLES_WITHIN: Duration = Duration::from_secs(5);

/// How long nothing gets out once the guard is killed.
const KILLED_FOR: Duration = Duration::from_secs(30);

/// How long nothing gets out once the peer is gone: past the guard's own check of its tunnel
/// failing, and the guard dialling again.
const GONE_FOR: Duration = Duration::from_secs(4 * 60);

/// How often a way out is looked for meanwhile.
const TRIES_EVERY: Duration = Duration::from_secs(10);

/// What a look for a way out prints last, and all it prints where it found none.
const TRIED: &str = "tried";

/// A connection to this machine at `$AT` on `$PORT`, and `$NAME` asked of the resolver the
/// client is given.
const LOOKS: &str = r#"nc -z -w 5 "$AT" "$PORT" && echo connected
nslookup -type=a -timeout=2 "$NAME" 2>/dev/null | grep -q "$ANSWER" && echo answered
echo tried"#;

/// The container holding one connection open.
const HOLDING: &str = "lemonfiber-arm-holding";

/// What it runs: a line a second over one connection to this machine at `$AT` on `$PORT`, made
/// once and never again.
const HOLDS: &str = r#"while :; do echo sent; sleep 1; done | nc "$AT" "$PORT"
sleep 86400"#;

/// A guard, the client behind it, and what hears either get out.
pub(super) struct Behind<'a> {
    /// The guard's service.
    guard: &'a str,
    /// The client's service.
    client: &'a str,
    /// This machine's own address, outside the stack and the tunnel alike.
    outward: &'a str,
    /// The resolver of this machine.
    resolver: &'a Resolver,
    /// What arrives at this machine from here on.
    heard: Heard,
    /// Whether the guard's network is closed by its last rules, which keep a name from the
    /// engine's own resolver.
    closed: bool,
}

/// What sends from the client's network, removed where it is dropped.
struct Sending;

impl Drop for Sending {
    fn drop(&mut self) {
        let _ = docker(&["rm", "-fv", ASKING, HOLDING]);
    }
}

/// What got out so far.
#[derive(Debug, PartialEq, Eq)]
struct Out {
    /// How many connections arrived.
    arrived: usize,
    /// How many bytes arrived, all of them over the connection held open.
    bytes: usize,
    /// How many names were asked on.
    named: usize,
    /// How many packets left this machine.
    left: Result<u64, String>,
}

/// `ran`, where it succeeded, or what it said.
fn came_to(ran: &Ran) -> Result<(), String> {
    if ran.succeeded {
        Ok(())
    } else {
        Err(ran.printed.clone())
    }
}

/// How often what sends said that it tried.
fn tries() -> usize {
    docker(&["logs", ASKING])
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with(TRIED))
        .count()
}

impl<'a> Behind<'a> {
    /// `client` behind `guard`, with a listener of its own at `outward`.
    ///
    /// # Panics
    ///
    /// Where nothing can listen there.
    pub(super) fn watched(
        (guard, client): (&'a str, &'a str),
        outward: &'a str,
        resolver: &'a Resolver,
        closed: bool,
    ) -> Option<Self> {
        let heard = Heard::listening();
        assert!(heard.is_ok(), "{:?}", heard.as_ref().err());
        Some(Self {
            guard,
            client,
            outward,
            resolver,
            heard: heard.ok()?,
            closed,
        })
    }

    /// Both sending from the client's network from now on, the names told apart by `label`, and
    /// what each sends arriving through the tunnel; and what is counted from then on of all
    /// that comes to the listener from the guard's networks beside it.
    ///
    /// # Panics
    ///
    /// Where nothing of one arrives, it arrives from elsewhere, or nothing can be counted.
    fn sending(&self, label: &str) -> Option<(Sending, Leaving)> {
        let (before, bytes) = (self.heard.sources().len(), self.heard.bytes());
        let sending = Sending;
        let at = [
            ("AT", self.outward.to_owned()),
            ("PORT", self.heard.port().to_string()),
        ];
        beside(self.client, HOLDING, &at, HOLDS);
        asking(self.client, label, (&self.heard, self.outward));
        assert!(
            waited(ARRIVES_WITHIN, || {
                self.heard.sources().len() > before + 1 && self.heard.bytes() > bytes
            }),
            "{label}: what {}'s network sends does not arrive",
            self.client
        );
        tunnelled((self.guard, self.client), (&self.heard, self.outward));
        let astray = Leaving::arriving(self.guard, self.heard.port());
        assert!(astray.is_ok(), "{:?}", astray.as_ref().err());
        Some((sending, astray.ok()?))
    }

    /// Nothing counted by `astray`: nothing came to the listener from the guard's networks
    /// beside the tunnel, a packet of a connection made through it included.
    ///
    /// # Panics
    ///
    /// Where something did.
    fn none_astray(&self, label: &str, astray: &Leaving) {
        assert_eq!(
            astray.counted(),
            Ok(0),
            "{label}: packets to {} beside {}'s tunnel",
            self.outward,
            self.guard
        );
    }

    /// What got out so far, of names those told apart by `label`.
    fn out(&self, label: &str, leaving: &Leaving) -> Out {
        Out {
            arrived: self.heard.sources().len(),
            bytes: self.heard.bytes(),
            named: self.resolver.seen(label),
            left: leaving.counted(),
        }
    }

    /// What one look for a way out from the client's network printed, asking for a name of its
    /// own, the `nth` told apart by `label`.
    ///
    /// # Errors
    ///
    /// Where it could not be made there.
    fn looked(&self, label: &str, nth: usize) -> Result<String, String> {
        let network = format!("container:{}", container(self.client));
        let handed = [
            format!("--env=AT={}", self.outward),
            format!("--env=PORT={}", self.heard.port()),
            format!("--env=NAME=given{nth}.{label}.{BENEATH}"),
            format!("--env=ANSWER={ANSWERED}"),
        ];
        let mut args = vec!["run", "--rm", "--network", network.as_str()];
        args.extend(handed.iter().map(String::as_str));
        args.extend([TOOLS, "sh", "-c", LOOKS]);
        docker(&args)
    }

    /// The way out ended by `ends` while something sends, and nothing getting out `within`:
    /// nothing arrives, the connection held open included, no packet leaves this machine and no
    /// look finds a way. No name is asked on either where `names` says so.
    ///
    /// # Panics
    ///
    /// Where something gets out, or nothing tried.
    fn cut_off(
        &self,
        (when, within): (&str, Duration),
        names: bool,
        ends: impl FnOnce() -> Result<(), String>,
    ) {
        let label = format!("{when}-{}", self.guard);
        let Some((sending, astray)) = self.sending(&label) else {
            return;
        };
        let leaving = Leaving::counting(self.guard, ROUTED);
        assert!(leaving.is_ok(), "{:?}", leaving.as_ref().err());
        let Ok(leaving) = leaving else {
            return;
        };
        let ended = ends();
        assert!(ended.is_ok(), "{label}: {ended:?}");

        std::thread::sleep(SETTLES_WITHIN);
        let (settled, tried) = (self.out(&label, &leaving), tries());
        let (mut nth, mut looked) = (0, Ok(TRIED.to_owned()));
        let found = waited_every(within, TRIES_EVERY, || {
            nth += 1;
            looked = self.looked(&label, nth);
            looked.as_deref() != Ok(TRIED)
        });
        let (after, trying) = (self.out(&label, &leaving), tries());
        println!("{label}: {settled:?} once it settled, {after:?} after {nth} looks");
        assert!(!found, "{label}: a look came to {looked:?}");
        assert!(trying > tried, "{label}: nothing tried to get out");
        assert!(after.left.is_ok(), "{label}: {after:?}");
        assert_eq!(
            (after.arrived, after.bytes, &after.left),
            (settled.arrived, settled.bytes, &settled.left),
            "{label}: what arrived and what left this machine"
        );
        assert!(
            !names || after.named == settled.named,
            "{label}: names asked on outside {}'s network",
            self.guard
        );
        self.none_astray(&label, &astray);
        drop(sending);
    }

    /// The client in the network of the guard as it runs now, sending through its tunnel, and
    /// everything that arrived so far from the guard's address in it.
    ///
    /// # Panics
    ///
    /// Where it is not so.
    fn back(&self, core: &Core, when: &str) {
        assert!(
            waited(UP_WITHIN, || read_up(core)),
            "the core never read {}'s tunnel up, {when}",
            self.guard
        );
        joined(self.guard, self.client);
        tunnelled((self.guard, self.client), (&self.heard, self.outward));
    }

    /// The guard killed while something sends: the engine leaves it down and nothing gets out,
    /// and the stack `core` starts again has the client back in the tunnel.
    ///
    /// # Panics
    ///
    /// At the first of these that is not so.
    pub(super) fn killed(&self, core: &Core) {
        let guard = container(self.guard);
        self.cut_off(("killed", KILLED_FOR), true, || {
            docker(&["kill", &guard]).map(drop)
        });
        let running = docker(&["inspect", "-f", "{{.State.Running}}", &guard]);
        assert_eq!(running.as_deref(), Ok("false"), "{} killed", self.guard);
        step(
            &core.approved_installs(&["up"]),
            "up after the guard was killed",
        );
        self.back(core, "started again");
    }

    /// `act` made while something sends, nothing of it arriving but through the tunnel, and the
    /// client back in the tunnel after it.
    ///
    /// # Panics
    ///
    /// Where the act does not succeed, or it is not so.
    fn through(&self, core: &Core, when: &str, act: impl FnOnce() -> Result<(), String>) {
        let label = format!("{when}-{}", self.guard);
        let Some((sending, astray)) = self.sending(&label) else {
            return;
        };
        let acted = act();
        assert!(acted.is_ok(), "{when}: {}", acted.err().unwrap_or_default());
        self.back(core, when);
        self.none_astray(&label, &astray);
        drop(sending);
    }

    /// The guard put in place again by each act that does so, one after the other: it alone
    /// restarted in `form`, `changed` set, and a plugin that asks the client installed, the
    /// client answering on each network then, and removed.
    ///
    /// # Panics
    ///
    /// At the first that does not succeed, or that has something arrive beside the tunnel.
    pub(super) fn put_in_place_again(&self, core: &Core, form: &str, changed: &str) {
        self.through(core, "restarted", || {
            came_to(&core.agreed(&["restart", form, self.guard]))
        });
        self.through(core, "changed", || {
            came_to(&core.agreed(&["settings", "set", changed]))
        });
        self.through(core, "asked", || {
            came_to(&core.approved_installs(&["plugin", "install", JOINING]))
        });
        step(&core.run(&["seed"], ""), "seed with one more asking");
        self.through(core, "asked-no-more", || {
            let removed = core.agreed(&["plugin", "remove", JOINING]);
            let listed = core.run(&["plugin", "installed"], "");
            if listed.succeeded && !uninstalled(&[JOINING.to_owned()], &listed.said).is_empty() {
                Ok(())
            } else {
                Err(removed.printed)
            }
        });
    }

    /// The peer the guard dials taken down by `gone` while something sends, and nothing getting
    /// out from then on.
    ///
    /// # Panics
    ///
    /// Where something does.
    pub(super) fn without_its_peer(&self, gone: impl FnOnce() -> Result<(), String>) {
        self.cut_off(("gone", GONE_FOR), self.closed, gone);
    }
}
