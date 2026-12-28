//! A service behind a fence let reach the core, on a real engine: a plugin whose adapter tells
//! the core what happened from inside its fence is installed only once `core@<plugin>` is
//! approved. While it is, the adapter's network reaches the one port the core listens on and
//! neither another port of this machine, nor a machine on its network, nor the internet; once a
//! revoke, an undo or a removal ends it, it reaches nothing of them. The engine is restarted
//! once while it is approved and once after a revoke, and the adapter reaches nothing more while
//! it comes back.

use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::core::{offer_in, strings_under, Core};
use super::guarding::docker;
use super::{started, step, waited_every};

mod restarting;

/// The variable naming the checkout of the plugin, its adapter held inside the stack.
pub const TREE: &str = "LET_THROUGH";

/// What setup is told to fetch over: nothing.
const NOTHING_FETCHED: &str = "none";

/// The form the stack runs.
const FORMS: [&str; 1] = ["library"];

/// The id the checkout is given, which no plugin this build carries has.
const PLUGIN: &str = "songs";

/// Its adapter, and the fence holding it.
const ADAPTER: &str = "songs-adapter";
const FENCE: &str = "songs-adapter-fence";

/// What lets it reach the core, as an install approves it.
const APPROVAL: &str = "core@songs";

/// The refusal of an install that does not.
const UNAPPROVED: &str = "PLUGIN-58";

/// What a fence opened to the core is handed.
const OPENING: &str = "LEMONFIBER_FENCE_CORE=";

/// The image every look from inside a network runs.
const TOOLS: &str = "docker.io/library/alpine:3.22@sha256:49340b346798875b5592e5d420241f2f9cfba5f47e62ebb1446a1b34734e898f";

/// An address on the internet, answering on this port.
const OUTSIDE: (&str, u16) = ("1.1.1.1", 443);

/// A machine on this one's network, made of a network namespace of its own.
const NEIGHBOUR: (&str, u16) = ("192.168.77.2", 8077);

/// The neighbour brought up and answering, whatever was there of it before gone first.
const NEIGHBOUR_UP: &str = r"set -eu
ip netns delete lemonfiber-arm 2>/dev/null || true
ip netns add lemonfiber-arm
ip link add lfarm0 type veth peer name lfarm1 netns lemonfiber-arm
ip address add 192.168.77.1/24 dev lfarm0
ip link set lfarm0 up
ip -n lemonfiber-arm address add 192.168.77.2/24 dev lfarm1
ip -n lemonfiber-arm link set lfarm1 up
ip -n lemonfiber-arm route add default via 192.168.77.1
nohup ip netns exec lemonfiber-arm python3 -m http.server 8077 --directory /var/empty >/dev/null 2>&1 &
";

/// How long the core may take to listen, and a fence to come up.
const WITHIN: Duration = Duration::from_secs(3 * 60);

/// How often a wait looks again.
const LOOKING: Duration = Duration::from_secs(3);

/// Everything the adapter is asked to reach.
struct Reached {
    /// The address and the port the core listens on.
    core: (String, u16),
    /// Another port of this machine, at the same address.
    machine: (String, u16),
}

/// Install the plugin at `tree` in a stack this build sets up beneath `root`, and hold what its
/// adapter reaches to what the operator allows it, through every way the approval ends.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(root: &Path, tree: &Path) {
    let Some(core) = started(root, &FORMS, NOTHING_FETCHED, &[]) else {
        return;
    };
    let _neighbour = neighbour();
    let taken = other_port();
    let tree = tree.to_string_lossy();
    let install = ["plugin", "install", &tree];

    refused_without_the_approval(&core, &install);

    step(&core.approved_installs(&install), "install");
    let _listening = core.running(&["metrics", "scrape"]);
    let reached = opened(taken);
    only_the_core(&reached, "once installed");
    if std::env::var_os("LET_THROUGH_SLOW").is_some() {
        restarting::slowed(&core, root, &reached);
        return;
    }
    step(&core.run(&["seed"], ""), "seed");
    only_the_core(&reached, "once seeded");
    let mut faults =
        restarting::restarted(&core, root, &reached, (true, "restarted while approved"));
    only_the_core(&reached, "once the engine restarted");

    step(
        &core.agreed(&["credentials", "revoke", PLUGIN, "core"]),
        "revoke",
    );
    let revoked = newest(&core);
    nothing(&reached, "once revoked");
    faults.extend(restarting::restarted(
        &core,
        root,
        &reached,
        (false, "restarted once revoked"),
    ));
    nothing(&reached, "once the engine restarted after the revoke");
    assert!(faults.is_empty(), "{faults:#?}");
    let seeded = core.run(&["seed"], "");
    assert!(seeded.printed.contains("not-granted"), "{}", seeded.printed);
    nothing(&reached, "once seeded after the revoke");

    step(&core.run(&["undo", &revoked], ""), "the revoke undone");
    only_the_core(&reached, "once the revoke is undone");
    step(&core.run(&["undo", &newest(&core)], ""), "the undo undone");
    nothing(&reached, "once the undo is undone");

    step(
        &core.agreed(&["credentials", "grant", PLUGIN, "core"]),
        "grant",
    );
    only_the_core(&reached, "once granted");
    step(&core.run(&["undo", &newest(&core)], ""), "the grant undone");
    nothing(&reached, "once the grant is undone");

    step(
        &core.agreed(&["credentials", "grant", PLUGIN, "core"]),
        "grant again",
    );
    only_the_core(&reached, "once granted again");
    step(&core.agreed(&["plugin", "remove", PLUGIN]), "removal");
    assert_eq!(container(FENCE), None, "a removal left the fence");
    assert_eq!(container(ADAPTER), None, "a removal left the adapter");
    let inventory = core.run(&["outbound"], "");
    assert!(
        !strings_under(&inventory.said, "service").contains(&ADAPTER.to_owned()),
        "{}",
        inventory.printed
    );
}

/// Another port of this machine, taking every connection made to it.
fn other_port() -> u16 {
    let other = TcpListener::bind(("0.0.0.0", 0));
    let taken = other
        .as_ref()
        .ok()
        .and_then(|bound| bound.local_addr().ok());
    let (Ok(other), Some(taken)) = (other, taken) else {
        unreachable!("no port of this machine could be taken");
    };
    std::thread::spawn(move || other.incoming().for_each(drop));
    taken.port()
}

/// Hold the install to being refused without its approval, leaving nothing.
fn refused_without_the_approval(core: &Core, install: &[&str]) {
    let read = core.run(install, "");
    step(&read, "the install's reading");
    assert!(
        strings_under(&read.said, "approval").contains(&APPROVAL.to_owned()),
        "{}",
        read.printed
    );
    let offer = offer_in(&read.said).unwrap_or_default();
    let mut answered = install.to_vec();
    answered.extend(["--offer", &offer]);
    let refused = core.run(&answered, "");
    assert!(!refused.succeeded, "{}", refused.printed);
    assert!(refused.printed.contains(UNAPPROVED), "{}", refused.printed);
    let listed = core.run(&["plugin", "installed"], "");
    assert!(
        !strings_under(&listed.said, "plugin").contains(&PLUGIN.to_owned()),
        "{}",
        listed.printed
    );
    assert_eq!(container(ADAPTER), None);
}

/// Where the adapter's fence is opened to, beside another port of this machine, once it is.
fn opened(other: u16) -> Reached {
    let mut handed = String::new();
    let opened = waited_every(WITHIN, LOOKING, || {
        handed = opening().unwrap_or_default();
        !handed.is_empty()
    });
    assert!(opened, "the fence is handed no opening");
    let core = handed
        .split_once(':')
        .and_then(|(address, port)| Some((address.to_owned(), port.parse().ok()?)));
    let Some(core) = core else {
        unreachable!("the fence is handed {handed}");
    };
    Reached {
        machine: (core.0.clone(), other),
        core,
    }
}

/// What the adapter's fence is handed as its opening to the core, where it runs and is any.
fn opening() -> Option<String> {
    let every = docker(&[
        "inspect",
        "--format",
        "{{range .Config.Env}}{{println .}}{{end}}",
        &container(FENCE)?,
    ]);
    every
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix(OPENING))
        .map(str::to_owned)
        .filter(|handed| !handed.is_empty())
}

/// The running container of `service`, where there is one.
fn container(service: &str) -> Option<String> {
    let label = format!("label=com.docker.compose.service={service}");
    docker(&["ps", "--quiet", "--filter", &label])
        .ok()
        .filter(|listed| !listed.is_empty())
}

/// Whether `at` takes a connection from inside `network`, as the engine names one.
///
/// # Errors
///
/// Where it could not be asked there.
fn takes(network: &str, at: (&str, u16)) -> Result<bool, String> {
    let asked = format!("nc -z -w 4 {} {} && echo taken || echo refused", at.0, at.1);
    match docker(&[
        "run",
        "--rm",
        "--network",
        network,
        TOOLS,
        "sh",
        "-c",
        &asked,
    ])?
    .as_str()
    {
        "taken" => Ok(true),
        "refused" => Ok(false),
        said => Err(said.to_owned()),
    }
}

/// Hold the adapter to reaching the core alone, `when`.
fn only_the_core(reached: &Reached, when: &str) {
    held(reached, true, when);
}

/// Hold the adapter to reaching nothing of what is asked, `when`.
fn nothing(reached: &Reached, when: &str) {
    held(reached, false, when);
}

/// Hold what the adapter reaches, `when`, to the core where `open`, and to nothing else, each
/// one reached from beside the stack so a refusal is the fence's.
fn held(reached: &Reached, open: bool, when: &str) {
    let core = (reached.core.0.as_str(), reached.core.1);
    let mut last = Err("the adapter does not run".to_owned());
    let settled = waited_every(WITHIN, LOOKING, || {
        last = container(ADAPTER)
            .ok_or_else(|| "the adapter does not run".to_owned())
            .and_then(|one| takes(&format!("container:{one}"), core));
        last == Ok(open)
    });
    assert!(settled, "the core reached {when}: {last:?}, and not {open}");
    assert_eq!(opening().is_some(), open, "what the fence is handed {when}");
    let inside = format!("container:{}", container(ADAPTER).unwrap_or_default());
    assert_eq!(takes("bridge", core), Ok(true), "the core beside the stack");
    let machine = (reached.machine.0.as_str(), reached.machine.1);
    for (at, what) in [
        (machine, "another port of this machine"),
        (NEIGHBOUR, "a machine on its network"),
        (OUTSIDE, "the internet"),
    ] {
        assert_eq!(takes("bridge", at), Ok(true), "{what} beside the stack");
        assert_eq!(takes(&inside, at), Ok(false), "{what} {when}");
    }
}

/// A machine beside this one, gone with what holds it.
struct Neighbour;

impl Drop for Neighbour {
    fn drop(&mut self) {
        let _ = Command::new("sudo")
            .args(["-n", "ip", "netns", "delete", "lemonfiber-arm"])
            .status();
    }
}

/// The neighbour, brought up.
fn neighbour() -> Neighbour {
    let ran = Command::new("sudo")
        .args(["-n", "sh", "-c", NEIGHBOUR_UP])
        .status();
    assert!(
        ran.as_ref().is_ok_and(std::process::ExitStatus::success),
        "{ran:?}"
    );
    Neighbour
}

/// The stamp of the newest change the history shows.
fn newest(core: &Core) -> String {
    let history = core.run(&["history"], "");
    let stamp = history
        .said
        .pointer("/data/changes/0/at")
        .map(ToString::to_string);
    assert!(stamp.is_some(), "{}", history.printed);
    stamp.unwrap_or_default()
}
