//! A stack the last release set up and runs, carried on by this build: everything keeps
//! working at the copies the release installed, and an update of the stack then brings every
//! plugin to this build's copy, after which each container is on its networks alone and a
//! second start changes nothing. How a stack stands otherwise is [`super::standing`]'s to
//! hold.
//!
//! The release's own stack is held to running and answering first, so what is wrong with it
//! is not read as the upgrade's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::Value;

mod fronted;

use fronted::routes_left;

use super::core::{Core, Ran};
use super::guarding::docker;
use super::standing::{
    answers, at, containers, documents, fronted_again, listed, on_its_networks, port_of, published,
    running, since, started_again, Going, DOOR, FENCE, SETTLES_WITHIN, WAITING,
};
use super::{household_answered, ports_held, started_by, step, waited, USENET};

/// The variable naming the released lemonfiber the stack is set up by.
pub const RELEASE: &str = "UPGRADE_RELEASE";

/// The variable naming a released lemonfiber whose own start of that stack fails before this
/// build is given it.
const STUCK: &str = "UPGRADE_STUCK";

/// The forms the stack runs: every curator and download client beside the household's library,
/// and the proxy its names lead through.
const FORMS: [&str; 3] = ["auto", "library", "proxy"];

/// The start of the stack in them.
const UP: [&str; 4] = ["up", FORMS[0], FORMS[1], FORMS[2]];

/// What the id of what a newer copy may bring beside a service ends with after the
/// service's: its egress, its adapter and its fence.
const BESIDE: [&str; 3] = ["-egress", "-adapter", FENCE];

/// How often the door is asked while the stack moves.
const ASKED_EVERY: Duration = Duration::from_millis(250);

/// A service asked over and over, and how long at most it went without answering.
struct Watched {
    /// Set once nobody asks any more.
    done: Arc<AtomicBool>,
    /// The asking.
    asking: JoinHandle<Duration>,
}

impl Watched {
    /// The service on `port`, asked from now on.
    fn on(port: u16) -> Self {
        let done = Arc::new(AtomicBool::new(false));
        let over = Arc::clone(&done);
        let asking = std::thread::spawn(move || {
            let mut answered = Instant::now();
            let mut away = Duration::ZERO;
            while !over.load(Ordering::Relaxed) {
                if answers(port) {
                    away = away.max(answered.elapsed());
                    answered = Instant::now();
                }
                std::thread::sleep(ASKED_EVERY);
            }
            away.max(answered.elapsed())
        });
        Self { done, asking }
    }

    /// The longest it went without answering.
    fn away(self) -> Duration {
        self.done.store(true, Ordering::Relaxed);
        self.asking.join().unwrap_or_default()
    }
}

/// Every check the doctor of `core` fails, with the service it is about.
///
/// # Panics
///
/// Where it reports no finding at all.
fn failing(core: &Core) -> BTreeSet<(String, String)> {
    let read = core.run(&["doctor"], "");
    let findings = read
        .said
        .pointer("/data/findings")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert!(!findings.is_empty(), "no finding:\n{}", read.printed);
    findings
        .iter()
        .filter(|one| at(one, "/verdict/outcome") == "fail")
        .map(|one| (at(one, "/check").to_owned(), at(one, "/service").to_owned()))
        .collect()
}

/// The service `up` says it left out of the project it wrote, whose container from before
/// still runs: the pass service, which runs this build's own published image, where none
/// was published.
fn left_out(up: &Ran) -> Option<&'static str> {
    documents(up)
        .any(|said| {
            said.pointer("/data/passing")
                .is_some_and(|why| !why.is_null())
        })
        .then_some(lemonfiber_core::pass::SERVICE)
}

/// Each plugin `ran` names at `pointer` as installed at another copy than this build's, with
/// the release its copy came with.
fn behind(ran: &Ran, pointer: &str) -> BTreeMap<String, String> {
    listed(ran, pointer)
        .filter(|one| one.get("from").is_some())
        .map(|one| {
            (
                at(one, "/plugin").to_owned(),
                at(one, "/shipped_in").to_owned(),
            )
        })
        .collect()
}

/// Bring every plugin `up` named as behind to this build's copy with an update of the
/// stack, once it is held to naming the same ones; how long that took.
///
/// # Panics
///
/// Where the update names others, makes no backup, leaves one at its copy, does not wait for
/// a run that is going, stops anything of a stack that ran whole, or does not end as
/// [`routes_left`] says.
fn brought_along(core: &Core, named: &BTreeMap<String, String>) -> Duration {
    let read = core.run(&["update", "stack"], "");
    step(&read, "an update read");
    println!("As it is shown:\n{}", core.shown(&["update", "stack"]));
    assert_eq!(&behind(&read, "/data/moves"), named, "what is behind");
    let begun = Instant::now();
    let approvals: Vec<&str> = listed(&read, "/data/moves")
        .filter_map(|one| one.get("approvals")?.as_array())
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    println!("The update asks for {approvals:?}.");
    let mut confirming = vec!["update", "stack", "--confirm"];
    for approval in &approvals {
        confirming.extend(["--approve", approval]);
    }
    let mut going = Some(Going::started());
    assert!(
        going.as_ref().is_some_and(Result::is_ok),
        "no run to wait for: {going:?}"
    );
    let update = core.heard(&confirming, ("", &[]), &mut |line| {
        if line.contains(WAITING) {
            going = None;
        }
    });
    routes_left(&update);
    assert!(
        going.is_none(),
        "the update did not wait for the run:\n{}",
        update.printed
    );
    let taken: BTreeSet<&str> = listed(&update, "/data/moved")
        .filter(|one| one.get("taken") == Some(&Value::Bool(true)))
        .map(|one| at(one, "/plugin"))
        .collect();
    assert_eq!(
        taken,
        named.keys().map(String::as_str).collect(),
        "what the update brought along:\n{}",
        update.printed
    );
    assert!(
        documents(&update).any(|said| !at(said, "/data/backup").is_empty()),
        "no backup:\n{}",
        update.printed
    );
    let stopped: Vec<&Value> = listed(&update, "/data/left_stopped").collect();
    assert!(stopped.is_empty(), "everything ran before: {stopped:?}");
    begun.elapsed()
}

/// Hold `updated` to every service of `after`, and to nothing more but what stands beside
/// one of these.
fn kept_whole(after: &BTreeMap<String, Value>, updated: &BTreeMap<String, Value>) {
    let lost: Vec<&String> = after
        .keys()
        .filter(|service| !updated.contains_key(*service))
        .collect();
    let stray: Vec<&String> = updated
        .keys()
        .filter(|service| {
            !after.contains_key(*service)
                && !BESIDE.iter().any(|suffix| {
                    service
                        .strip_suffix(suffix)
                        .is_some_and(|whose| after.contains_key(whose))
                })
        })
        .collect();
    assert!(
        lost.is_empty() && stray.is_empty(),
        "the update lost {lost:?} and started {stray:?}"
    );
}

/// Each service of `updated` that another container runs than did in `after`.
fn created<'a>(
    after: &BTreeMap<String, Value>,
    updated: &'a BTreeMap<String, Value>,
) -> BTreeSet<&'a str> {
    let id = |held: &BTreeMap<String, Value>, service: &str| {
        held.get(service).map(|one| at(one, "/Id").to_owned())
    };
    updated
        .keys()
        .map(String::as_str)
        .filter(|service| id(after, service) != id(updated, service))
        .collect()
}

/// Start the stack beneath `root` with the release [`STUCK`] names, where it names one, held
/// to failing and to leaving what runs running.
///
/// # Panics
///
/// Where that start succeeds, or a container stops over it.
fn stuck(root: &Path) {
    let Some(release) = std::env::var_os(STUCK) else {
        return;
    };
    let before = running("the release", None);
    let up = Core::of(Path::new(&release), root).approved_installs(&UP);
    assert!(!up.succeeded, "it is not stuck:\n{}", up.printed);
    let after = running("the release between", None);
    assert_eq!(since(&before), since(&after), "the start that failed");
    println!("A start by the release between failed and changed no container.");
}

/// A stack the lemonfiber at `release` sets up beneath `root`, held to running whole, then
/// started by this build under the same settings, which prints how long the door was away
/// and what every container holds in memory at rest.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(release: &Path, root: &Path) {
    let released = Core::of(release, root);
    let Some(released) = started_by(released, root, (&FORMS, &[], false), USENET.protocol, &[])
    else {
        return;
    };
    let before = running("the release", None);
    let door = before.get(DOOR).cloned().unwrap_or_default();
    let port = port_of(&published(&door));
    assert!(
        !before.contains_key(&format!("{DOOR}{FENCE}"))
            && port.is_some_and(|port| waited(SETTLES_WITHIN, || answers(port))),
        "the release's {DOOR} does not answer at a port of its own: {port:?}"
    );
    let failed = failing(&released);
    println!("The release's doctor fails {failed:?}.");

    stuck(root);

    let core = Core::beneath(root);
    let watched = port.map(Watched::on);
    let up = core.approved_installs(&UP);
    let away = watched.map(Watched::away).unwrap_or_default();
    assert!(
        up.succeeded,
        "up failed:\n{}\nwhat holds the host's ports:\n{}",
        up.printed,
        ports_held()
    );
    println!(
        "The {DOOR} went {:.1} seconds at most without answering.",
        away.as_secs_f64()
    );

    let left_out = left_out(&up);
    let after = running("this build", left_out);
    assert!(port.is_some_and(answers), "the {DOOR} behind its fence");
    println!("This build leaves out {left_out:?}.");
    assert!(
        containers().is_ok_and(|held| left_out.is_none_or(|service| !held.contains_key(service))),
        "the start left the container of {left_out:?}"
    );
    let named = behind(&up, "/data/moves");
    println!("Behind after the start: {named:?}.");
    let guards: Vec<&Value> = listed(&up, "/data/guards")
        .filter(|one| one.get("taken") != Some(&Value::Bool(true)))
        .collect();
    assert!(guards.is_empty(), "a guard did not move: {guards:?}");
    assert!(
        !named.is_empty(),
        "the release shipped every copy this build does"
    );
    step(&core.run(&["seed"], ""), "seed with plugins behind");
    let fails = failing(&core);
    let broken: Vec<_> = fails.difference(&failed).collect();
    assert!(broken.is_empty(), "the start broke {broken:?}");
    let took = brought_along(&core, &named);
    println!(
        "The update of the stack took {:.0} seconds.",
        took.as_secs_f64()
    );
    let updated = running("this build, updated", left_out);
    println!("The update created {:?} again.", created(&after, &updated));
    kept_whole(&after, &updated);
    on_its_networks(&updated);
    fronted_again(&core, root);
    household_answered(&core, &FORMS, &[]);
    let fails = failing(&core);
    println!("This build's doctor fails {fails:?}, the release's {failed:?}.");
    let broken: Vec<_> = fails.difference(&failed).collect();
    assert!(broken.is_empty(), "the update broke {broken:?}");

    started_again(&core, root, &UP);
    assert!(
        behind(&core.run(&["update", "stack"], ""), "/data/moves").is_empty(),
        "a plugin is still behind"
    );
    let resting = docker(&[
        "stats",
        "--no-stream",
        "--format",
        "{{.Name}}\t{{.MemUsage}}",
    ]);
    assert!(resting.is_ok(), "{resting:?}");
    println!("Memory at rest:\n{}", resting.unwrap_or_default());
}
