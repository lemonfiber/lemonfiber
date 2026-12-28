//! A stack the last release set up and runs, carried on by this build: every container the
//! release created is created again as this build writes it, what a service now behind a
//! fence published is published by its fence, and everything keeps working at the copies the
//! release installed; an update of the stack then brings every plugin to this build's copy,
//! the update of each plugin is undone and undone again, and a second start changes nothing.
//!
//! The release's own stack is held to running and answering first, so what is wrong with it
//! is not read as the upgrade's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use lemonfiber_core::plugin::configuration;
use lemonfiber_core::ports::docker::ENTRY_LABEL;
use lemonfiber_core::project::{FILE, LABELS};
use serde_json::Value;

use super::core::{Core, Ran};
use super::guarding::{docker, TOOLS};
use super::{household_answered, http, ports_held, started_by, step, undoing, waited, USENET};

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

/// The service that publishes a port and keeps an address of its own, behind a fence.
const DOOR: &str = "door";

/// The household's proxy.
const PROXY: &str = "caddy";

/// The table its adapter keeps in its configuration directory.
const TABLE: &str = "routing.json";

/// What the id of the fence of a service ends with after the service's.
const FENCE: &str = "-fence";

/// What the id of what a newer copy may bring beside a service ends with after the
/// service's: its egress, its adapter and its fence.
const BESIDE: [&str; 3] = ["-egress", "-adapter", FENCE];

/// The service a run is going of while the stack is updated.
const ONCE: &str = "tidying";

/// The container that run goes in.
const RUN: &str = "lemonfiber-tidying-run";

/// How many seconds that run goes for where nothing ends it.
const GOES_FOR: &str = "1800";

/// What the update says once it waits for that run.
const WAITING: &str = "waiting for a run of tidying to end";

/// How long every container may take to run and be healthy.
const SETTLES_WITHIN: Duration = Duration::from_secs(10 * 60);

/// How often the door is asked while the stack moves.
const ASKED_EVERY: Duration = Duration::from_millis(250);

/// How long the door may take to answer once asked.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

/// Every container of the stack, by its service, as the engine inspects it.
fn containers() -> Result<BTreeMap<String, Value>, String> {
    let listed = docker(&[
        "ps",
        "--all",
        "--quiet",
        "--filter",
        "label=com.docker.compose.project=lemonfiber",
        "--filter",
        "label=com.docker.compose.oneoff=False",
    ])?;
    let mut inspecting = vec!["inspect"];
    inspecting.extend(listed.split_whitespace());
    let inspected: Vec<Value> =
        serde_json::from_str(&docker(&inspecting)?).map_err(|why| why.to_string())?;
    Ok(inspected
        .into_iter()
        .filter_map(|one| Some((label(&one, "com.docker.compose.service")?, one)))
        .collect())
}

/// What `container` is labelled with under `name`.
fn label(container: &Value, name: &str) -> Option<String> {
    container
        .pointer("/Config/Labels")?
        .get(name)?
        .as_str()
        .map(str::to_owned)
}

/// The text `held` holds at `pointer`, or nothing written.
fn at<'a>(held: &'a Value, pointer: &str) -> &'a str {
    held.pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// Whether `container` runs, and is healthy where it says.
fn settled(container: &Value) -> bool {
    at(container, "/State/Status") == "running"
        && ["", "healthy"].contains(&at(container, "/State/Health/Status"))
}

/// Every document `ran` printed.
pub(super) fn documents(ran: &Ran) -> impl Iterator<Item = &Value> {
    std::iter::once(&ran.said).chain(ran.said.as_array().into_iter().flatten())
}

/// What `ran` lists at `pointer`, in every document it printed.
fn listed<'a>(ran: &'a Ran, pointer: &'a str) -> impl Iterator<Item = &'a Value> {
    documents(ran)
        .filter_map(move |said| said.pointer(pointer)?.as_array())
        .flatten()
}

/// Every container of the stack `whose` set up, but one of a service `left_out` of the
/// project, once each runs and is healthy.
///
/// # Panics
///
/// Where one does not within [`SETTLES_WITHIN`], naming each.
fn running(whose: &str, left_out: Option<&str>) -> BTreeMap<String, Value> {
    let mut held = Err("the engine was not asked".to_owned());
    let came_up = waited(SETTLES_WITHIN, || {
        held = containers().map(|mut held| {
            held.retain(|service, _| left_out != Some(service.as_str()));
            held
        });
        held.as_ref()
            .is_ok_and(|held| !held.is_empty() && held.values().all(settled))
    });
    let unsettled: Vec<(&String, Option<&Value>)> = held
        .iter()
        .flatten()
        .filter(|(_, container)| !settled(container))
        .map(|(service, container)| (service, container.pointer("/State")))
        .collect();
    assert!(
        came_up,
        "the stack of {whose} does not run whole: {unsettled:?} {:?}",
        held.as_ref().err()
    );
    held.unwrap_or_default()
}

/// Every port `container` publishes with where on this machine, or null where it
/// publishes none.
fn published(container: &Value) -> Value {
    container
        .pointer("/HostConfig/PortBindings")
        .filter(|ports| ports.as_object().is_some_and(|ports| !ports.is_empty()))
        .cloned()
        .unwrap_or_default()
}

/// Each address `container` was given to keep, by the network it keeps it on.
fn addressed(container: &Value) -> BTreeMap<String, String> {
    container
        .pointer("/NetworkSettings/Networks")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(network, held)| {
            (
                network.clone(),
                at(held, "/IPAMConfig/IPv4Address").to_owned(),
            )
        })
        .filter(|(_, address)| !address.is_empty())
        .collect()
}

/// The first port on this machine `ports` publish on.
fn port_of(ports: &Value) -> Option<u16> {
    ports
        .as_object()?
        .values()
        .find_map(|bound| bound.get(0)?.get("HostPort")?.as_str()?.parse().ok())
}

/// Whether what listens on `port` of this machine answers over HTTP, whatever it answers.
fn answers(port: u16) -> bool {
    http::call_within("GET", port, "/", "", None, ANSWERS_WITHIN).is_ok()
}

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

/// The document the project holds as `named`, among the files `container` was created from.
fn document(container: &Value, named: &str) -> Result<Value, String> {
    let files = label(container, "com.docker.compose.project.config_files").unwrap_or_default();
    let file = files
        .split(',')
        .find(|file| file.ends_with(named))
        .ok_or_else(|| format!("no {named} among {files}"))?;
    let written = std::fs::read_to_string(file).map_err(|why| format!("{file}: {why}"))?;
    serde_norway::from_str(&written).map_err(|why| why.to_string())
}

/// The digest the project gives each service's entry, from the labels file beside the
/// project `container` was created from.
fn entries(container: &Value) -> Result<BTreeMap<String, String>, String> {
    let read = document(container, LABELS)?;
    Ok(read
        .get("services")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(service, one)| {
            let entry = one.get("labels")?.get(ENTRY_LABEL)?.as_str()?;
            Some((service.clone(), entry.to_owned()))
        })
        .collect())
}

/// Every network the project gives each service, as the engine names it, from the project
/// `container` was created from: none for one that runs inside another's network or on none.
fn joined(container: &Value) -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    let read = document(container, FILE)?;
    let named = |network: &str| {
        read.pointer(&format!("/networks/{network}/name"))
            .and_then(Value::as_str)
            .unwrap_or(network)
            .to_owned()
    };
    Ok(read
        .get("services")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(service, one)| {
            let networks = match one.get("networks") {
                Some(Value::Array(listed)) => {
                    listed.iter().filter_map(Value::as_str).map(named).collect()
                }
                Some(Value::Object(keyed)) => keyed.keys().map(|one| named(one)).collect(),
                _ => BTreeSet::new(),
            };
            (service.clone(), networks)
        })
        .collect())
}

/// Hold every container of `held`, but one of a service `left_out` of the project this build
/// writes, to standing on exactly the networks the project gives its service.
///
/// # Panics
///
/// Where one misses a network or stands on one more, naming each service with both.
fn on_its_networks(held: &BTreeMap<String, Value>, left_out: Option<&str>) {
    let written = held
        .get(&format!("{DOOR}{FENCE}"))
        .ok_or_else(|| format!("no fence of {DOOR}"))
        .and_then(joined);
    assert!(
        written
            .as_ref()
            .is_ok_and(|written| written.values().any(|networks| !networks.is_empty())),
        "no networks read from the project: {written:?}"
    );
    let written = written.unwrap_or_default();
    let astray: Vec<String> = held
        .iter()
        .filter(|(service, _)| left_out != Some(service.as_str()))
        .filter_map(|(service, container)| {
            let stands: BTreeSet<String> = container
                .pointer("/NetworkSettings/Networks")
                .and_then(Value::as_object)
                .into_iter()
                .flat_map(|networks| networks.keys().cloned())
                .filter(|network| network != "none")
                .collect();
            let wanted = written.get(service);
            (wanted != Some(&stands))
                .then(|| format!("{service} stands on {stands:?} and is written on {wanted:?}"))
        })
        .collect();
    assert!(
        astray.is_empty(),
        "not on the networks the project gives them:\n{}",
        astray.join("\n")
    );
    println!(
        "Each of {} containers is on its networks alone.",
        held.len()
    );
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

/// Hold every container of `after`, but one of a service `left_out` of the project this
/// build writes, to being created as this build writes its service, what
/// the door published `before` to being published by its fence at every address the door
/// kept, and each service behind a fence to running inside it and publishing nothing.
fn behind_fences(before: &Value, after: &BTreeMap<String, Value>, left_out: Option<&str>) {
    let services: Vec<&String> = after.keys().collect();
    let fence = after.get(&format!("{DOOR}{FENCE}"));
    assert!(fence.is_some(), "no fence of {DOOR} among {services:?}");
    let Some(fence) = fence else {
        return;
    };
    assert_eq!(published(fence), published(before), "the door's ports");
    let kept = addressed(fence);
    for (network, address) in addressed(before) {
        assert_eq!(kept.get(&network), Some(&address), "{network}");
    }
    let entries = entries(fence);
    assert!(entries.is_ok(), "{entries:?}");
    let entries = entries.unwrap_or_default();
    assert!(
        left_out.is_none_or(|service| !entries.contains_key(service)),
        "{left_out:?} is said to be left out and is written"
    );
    let stale: Vec<&String> = after
        .iter()
        .filter(|(service, container)| {
            left_out != Some(service.as_str())
                && label(container, ENTRY_LABEL).as_ref() != entries.get(*service)
        })
        .map(|(service, _)| service)
        .collect();
    assert!(
        stale.is_empty(),
        "not created as this build writes them: {stale:?}"
    );
    for (service, container) in after {
        let Some(fence) = after.get(&format!("{service}{FENCE}")) else {
            continue;
        };
        assert_eq!(
            at(container, "/HostConfig/NetworkMode"),
            format!("container:{}", at(fence, "/Id")),
            "{service}"
        );
        assert_eq!(published(container), Value::Null, "{service}");
    }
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

/// A run of [`ONCE`] as Compose labels one, going until it is dropped.
#[derive(Debug)]
struct Going;

impl Going {
    /// The run, started.
    fn started() -> Result<Self, String> {
        docker(&[
            "run",
            "--detach",
            "--rm",
            "--name",
            RUN,
            "--network",
            "none",
            "--label",
            "com.docker.compose.project=lemonfiber",
            "--label",
            &format!("com.docker.compose.service={ONCE}"),
            "--label",
            "com.docker.compose.oneoff=True",
            TOOLS,
            "sleep",
            GOES_FOR,
        ])
        .map(|_| Self)
    }
}

impl Drop for Going {
    fn drop(&mut self) {
        let _ = docker(&["rm", "--force", RUN]);
    }
}

/// Bring every plugin `up` named as behind to this build's copy with an update of the
/// stack, once it is held to naming the same ones; how long that took.
///
/// # Panics
///
/// Where the update names others, makes no backup, leaves one at its copy, does not wait for
/// a run that is going, or stops anything of a stack that ran whole.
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
    step(&update, "an update of the stack");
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

/// Every plugin the history of `core` offers to go back on, with each service it runs.
fn undoable(core: &Core) -> BTreeMap<String, Vec<String>> {
    listed(&core.run(&["history"], ""), "/data/changes")
        .filter_map(|change| {
            let update = change.get("update")?;
            let services = update.get("services")?.as_array()?;
            let named = services.iter().map(|one| at(one, "/service").to_owned());
            Some((at(update, "/plugin").to_owned(), named.collect()))
        })
        .collect()
}

/// Undo the update of each plugin that can be undone, holding every service of it to running
/// the image of `before` the update, then undo that, holding each to the image it was
/// `brought` to.
///
/// The release is only where an older copy of a plugin comes from: nothing the product does
/// is there for it, and what only that release breaks here takes this step out.
///
/// # Panics
///
/// Where none can be, none runs another image for it, or one does not come back to either.
fn there_and_back(
    core: &Core,
    left_out: Option<&str>,
    before: &BTreeMap<String, Value>,
    brought: &BTreeMap<String, Value>,
) {
    let image = |held: &BTreeMap<String, Value>, service: &str| {
        held.get(service)
            .map(|one| at(one, "/Config/Image").to_owned())
    };
    let undoable = undoable(core);
    println!("What can be undone: {undoable:?}.");
    let mut moved = false;
    for (plugin, services) in &undoable {
        for (what, wanted) in [("undone", before), ("undone twice", brought)] {
            let undo = core.run(&["undo", &undoing::updated(core, plugin)], "");
            step(&undo, &format!("the update of {plugin} {what}"));
            let runs = running(&format!("this build, {plugin} {what}"), left_out);
            for service in services {
                assert_eq!(
                    image(&runs, service),
                    image(wanted, service),
                    "{service} of {plugin} {what}"
                );
            }
        }
        moved |= services
            .iter()
            .any(|service| image(before, service) != image(brought, service));
    }
    assert!(moved, "no update that can be undone moved an image");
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

/// The directory of the project beneath `root`.
fn stack_of(root: &Path) -> PathBuf {
    root.join("data").join("lemonfiber").join("stack")
}

/// Seed `core` once the proxy's table is deleted, as an operator does where the proxy refuses
/// a configuration written by another than its adapter, and hold the core to applying the
/// table again.
///
/// The adapter 0.19.2 shipped wrote a configuration without the server Caddy answers its
/// metrics on, and the one this build ships reads such a file as edited by hand. This is
/// done while the last release is 0.19.2, and goes once it is 0.20.0.
///
/// # Panics
///
/// Where there is no table to delete, where the seed fails, or where no table is written.
fn refronted(core: &Core, root: &Path) {
    let table = configuration(&stack_of(root), PROXY).join(TABLE);
    let deleted = std::fs::remove_file(&table);
    assert!(deleted.is_ok(), "{}: {deleted:?}", table.display());
    println!("Deleted {}, as an operator would.", table.display());
    step(&core.run(&["seed"], ""), "seed with the proxy's table gone");
    assert!(table.is_file(), "{} is not written again", table.display());
}

/// What the project says of `service` beneath `root`: its entry, and the digest a container
/// of it is labelled with.
fn written(root: &Path, service: &str) -> [String; 2] {
    let stack = stack_of(root);
    [FILE, LABELS].map(|file| {
        let text = std::fs::read_to_string(stack.join(file)).unwrap_or_default();
        text.lines()
            .skip_while(|line| *line != format!("  {service}:"))
            .enumerate()
            .take_while(|(at, line)| *at == 0 || line.starts_with("   "))
            .map(|(_, line)| line)
            .collect::<Vec<_>>()
            .join("\n")
    })
}

/// What the engine says a container was created from and stands on.
fn stands(container: &Value) -> String {
    ["/Config/Labels", "/Image", "/NetworkSettings/Networks"]
        .map(|pointer| format!("{:?}", container.pointer(pointer)))
        .join("\n")
}

/// Start the stack again, holding every container to staying as it is.
///
/// # Panics
///
/// Where one was created or started again, with what the project and the engine say of it
/// before and after.
fn started_again(core: &Core, root: &Path, left_out: Option<&str>) {
    let first = running("this build", left_out);
    let before: BTreeMap<&String, [String; 2]> = first
        .keys()
        .map(|service| (service, written(root, service)))
        .collect();
    step(&core.approved_installs(&UP), "a second up");
    let second = running("this build", left_out);
    let (was, is) = (since(&first), since(&second));
    let moved: Vec<String> = first
        .iter()
        .filter(|(service, _)| was.get(service.as_str()) != is.get(service.as_str()))
        .map(|(service, container)| {
            format!(
                "{service} was\n{:?}\n{}\nand is\n{:?}\n{}",
                before.get(service),
                stands(container),
                written(root, service),
                second.get(service).map(stands).unwrap_or_default()
            )
        })
        .collect();
    assert!(
        moved.is_empty() && was.len() == is.len(),
        "a second up created or started a container again:\n{}",
        moved.join("\n\n")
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

/// Which container runs each service, and since when.
fn since(held: &BTreeMap<String, Value>) -> BTreeMap<&str, (&str, &str)> {
    held.iter()
        .map(|(service, container)| {
            (
                service.as_str(),
                (at(container, "/Id"), at(container, "/State/StartedAt")),
            )
        })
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
    println!(
        "The release's {DOOR} publishes {} and keeps {:?}.",
        published(&door),
        addressed(&door)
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
    behind_fences(&door, &after, left_out);
    on_its_networks(&after, left_out);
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
    on_its_networks(&updated, left_out);
    there_and_back(&core, left_out, &after, &updated);
    on_its_networks(&running("this build, back", left_out), left_out);
    refronted(&core, root);
    household_answered(&core, &FORMS, &[]);
    let fails = failing(&core);
    println!("This build's doctor fails {fails:?}, the release's {failed:?}.");
    let broken: Vec<_> = fails.difference(&failed).collect();
    assert!(broken.is_empty(), "the update broke {broken:?}");

    started_again(&core, root, left_out);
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
