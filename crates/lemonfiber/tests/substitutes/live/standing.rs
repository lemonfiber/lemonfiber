//! How a stack this build set up stands while it runs: each container as the project writes it,
//! behind its fence and on its networks alone; a second start that changes nothing; a proxy
//! whose configuration was edited by hand put right as an operator does; what the engine makes
//! of a restart of a stopped service; and a backup that waits for a scheduled run.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use lemonfiber_core::plugin::configuration;
use lemonfiber_core::ports::docker::ENTRY_LABEL;
use lemonfiber_core::project::{FILE, LABELS};
use serde_json::Value;

use super::core::{Core, Ran};
use super::guarding::{docker, TOOLS};
use super::{http, step, waited};

/// Whose stack a container that does not settle is said to be of.
const OURS: &str = "this build";

/// The service that publishes a port and keeps an address of its own, behind a fence.
pub(super) const DOOR: &str = "door";

/// The media server.
const MEDIA: &str = "jellyfin";

/// The household's proxy.
const PROXY: &str = "caddy";

/// The table its adapter keeps in its configuration directory.
const TABLE: &str = "routing.json";

/// The configuration its adapter writes beside it, which the proxy loads.
const CONFIGURATION: &str = "caddy.json";

/// The step that hands the proxy its routes, as an act and a seed name it.
pub(super) const ROUTES: &str = "The proxy's routes";

/// The states the proxy's routes are read back in: applied by that seed, which starts the
/// proxy again, and in place already.
const IN_PLACE: [&str; 2] = ["restarted", "already-wired"];

/// What the id of the fence of a service ends with after the service's.
pub(super) const FENCE: &str = "-fence";

/// The service a run is going of while an operation needs the files still.
const ONCE: &str = "tidying";

/// The container that run goes in.
const RUN: &str = "lemonfiber-tidying-run";

/// How many seconds that run goes for where nothing ends it.
const GOES_FOR: &str = "1800";

/// What an operation that needs the files still says once it waits for that run.
pub(super) const WAITING: &str = "waiting for a run of tidying to end";

/// How long every container may take to run and be healthy.
pub(super) const SETTLES_WITHIN: Duration = Duration::from_secs(10 * 60);

/// How long the door may take to answer once asked.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

/// Hold the stack `core` runs beneath `root` with `forms`, seeded, to standing as its project
/// writes it, and to staying so over a second start, a proxy configuration edited by hand and
/// a restart of the media server.
///
/// # Panics
///
/// At the first of these that is otherwise, naming it.
pub(super) fn held(core: &Core, root: &Path, forms: &[&str]) {
    let stack = running(OURS, None);
    fenced(&stack);
    on_its_networks(&stack);
    let mut up = vec!["up"];
    up.extend(forms);
    started_again(core, root, &up);
    edited_by_hand(core, root);
    restarted_from_a_stop();
    running(OURS, None);
}

/// Every container of the stack, by its service, as the engine inspects it.
pub(super) fn containers() -> Result<BTreeMap<String, Value>, String> {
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
pub(super) fn at<'a>(held: &'a Value, pointer: &str) -> &'a str {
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
pub(super) fn listed<'a>(ran: &'a Ran, pointer: &'a str) -> impl Iterator<Item = &'a Value> {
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
pub(super) fn running(whose: &str, left_out: Option<&str>) -> BTreeMap<String, Value> {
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
pub(super) fn published(container: &Value) -> Value {
    container
        .pointer("/HostConfig/PortBindings")
        .filter(|ports| ports.as_object().is_some_and(|ports| !ports.is_empty()))
        .cloned()
        .unwrap_or_default()
}

/// The first port on this machine `ports` publish on.
pub(super) fn port_of(ports: &Value) -> Option<u16> {
    ports
        .as_object()?
        .values()
        .find_map(|bound| bound.get(0)?.get("HostPort")?.as_str()?.parse().ok())
}

/// Whether what listens on `port` of this machine answers over HTTP, whatever it answers.
pub(super) fn answers(port: u16) -> bool {
    http::call_within("GET", port, "/", "", None, ANSWERS_WITHIN).is_ok()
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

/// Hold every container of `held` to standing on exactly the networks the project gives its
/// service.
///
/// # Panics
///
/// Where one misses a network or stands on one more, naming each service with both.
pub(super) fn on_its_networks(held: &BTreeMap<String, Value>) {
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

/// Hold every container of `held` to being created as the project writes its service, the
/// door's fence to publishing a port that answers, and each service behind a fence to running
/// inside it and publishing nothing.
///
/// # Panics
///
/// Where one stands otherwise, naming it.
fn fenced(held: &BTreeMap<String, Value>) {
    let services: Vec<&String> = held.keys().collect();
    let fence = held.get(&format!("{DOOR}{FENCE}"));
    assert!(fence.is_some(), "no fence of {DOOR} among {services:?}");
    let Some(fence) = fence else {
        return;
    };
    let port = port_of(&published(fence));
    assert!(
        port.is_some_and(|port| waited(SETTLES_WITHIN, || answers(port))),
        "the fence of {DOOR} answers at no port: {port:?}"
    );
    let entries = entries(fence);
    assert!(entries.is_ok(), "{entries:?}");
    let entries = entries.unwrap_or_default();
    let stale: Vec<&String> = held
        .iter()
        .filter(|(service, container)| {
            label(container, ENTRY_LABEL).as_ref() != entries.get(*service)
        })
        .map(|(service, _)| service)
        .collect();
    assert!(
        stale.is_empty(),
        "not created as the project writes them: {stale:?}"
    );
    for (service, container) in held {
        let Some(fence) = held.get(&format!("{service}{FENCE}")) else {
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

/// The directory of the project beneath `root`.
fn stack_of(root: &Path) -> PathBuf {
    root.join("data").join("lemonfiber").join("stack")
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

/// Start the stack again as `up` does, holding every container to staying as it is.
///
/// # Panics
///
/// Where one was created or started again, with what the project and the engine say of it
/// before and after.
pub(super) fn started_again(core: &Core, root: &Path, up: &[&str]) {
    let first = running(OURS, None);
    let before: BTreeMap<&String, [String; 2]> = first
        .keys()
        .map(|service| (service, written(root, service)))
        .collect();
    step(&core.approved_installs(up), "a second up");
    let second = running(OURS, None);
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

/// Which container runs each service, and since when.
pub(super) fn since(held: &BTreeMap<String, Value>) -> BTreeMap<&str, (&str, &str)> {
    held.iter()
        .map(|(service, container)| {
            (
                service.as_str(),
                (at(container, "/Id"), at(container, "/State/StartedAt")),
            )
        })
        .collect()
}

/// Edit the proxy's configuration as somebody does by hand, and hold a seed to leaving it and
/// failing over it, naming the routes, until it is put right as [`fronted_again`] does.
///
/// # Panics
///
/// Where it cannot be edited, or where a seed takes it for its own or writes over it.
fn edited_by_hand(core: &Core, root: &Path) {
    let file = configuration(&stack_of(root), PROXY).join(CONFIGURATION);
    let written = edited(&file);
    assert!(written.is_ok(), "{written:?}");
    let seeded = core.run(&["seed"], "");
    let states = routes(&seeded);
    assert!(
        !seeded.succeeded && states.len() == 1 && !IN_PLACE.contains(&states.concat().as_str()),
        "{states:?} over a configuration edited by hand:\n{}",
        seeded.printed
    );
    assert_eq!(
        std::fs::read_to_string(&file).ok(),
        written.ok(),
        "the edit was written over"
    );
    fronted_again(core, root);
}

/// The configuration at `file` with a setting of its own beside the server's, in the place of
/// what was there: what it holds now.
///
/// # Errors
///
/// Why it could not be read or written.
fn edited(file: &Path) -> Result<String, String> {
    let said = |why: std::io::Error| format!("{}: {why}", file.display());
    let text = std::fs::read_to_string(file).map_err(said)?;
    let mut read: Value = serde_json::from_str(&text).map_err(|why| why.to_string())?;
    read.as_object_mut()
        .ok_or_else(|| format!("{} holds no settings", file.display()))?
        .insert("logging".to_owned(), serde_json::json!({}));
    let beside = file.with_extension("edited");
    std::fs::write(&beside, read.to_string()).map_err(said)?;
    std::fs::rename(&beside, file).map_err(said)?;
    Ok(read.to_string())
}

/// The state each connection named [`ROUTES`] came to in `seeded`.
fn routes(seeded: &Ran) -> Vec<&str> {
    listed(seeded, "/data/wirings")
        .filter(|one| at(one, "/connection") == ROUTES)
        .map(|one| at(one, "/state/state"))
        .collect()
}

/// Seed `core` once the proxy's table is deleted, as an operator does where the proxy refuses
/// a configuration written by another than its adapter, and hold the core to applying the
/// table again and to finding it in place at the seed after that.
///
/// # Panics
///
/// Where there is no table to delete, where a seed fails, where no table is written, or where
/// the routes are not applied once and then in place.
pub(super) fn fronted_again(core: &Core, root: &Path) {
    let table = configuration(&stack_of(root), PROXY).join(TABLE);
    let deleted = std::fs::remove_file(&table);
    assert!(deleted.is_ok(), "{}: {deleted:?}", table.display());
    println!("Deleted {}, as an operator would.", table.display());
    for state in IN_PLACE {
        let seeded = core.run(&["seed"], "");
        step(&seeded, "seed with the proxy's table gone");
        assert!(table.is_file(), "{} is not written again", table.display());
        assert_eq!(routes(&seeded), [state], "{}", seeded.printed);
    }
}

/// Hold the engine to starting a service that is stopped where it is asked to restart it:
/// why nothing may restart a service while its files are copied or put back.
///
/// # Panics
///
/// Where the media server does not stop, or does not run once it was restarted.
fn restarted_from_a_stop() {
    for (action, leaves) in [("stop", "exited"), ("restart", "running")] {
        let ran = docker(&["compose", "--project-name", "lemonfiber", action, MEDIA]);
        assert!(ran.is_ok(), "{ran:?}");
        let held = containers().unwrap_or_default();
        let state = held.get(MEDIA).map(|one| at(one, "/State/Status"));
        assert_eq!(state, Some(leaves), "{MEDIA} after {action}");
    }
}

/// A run of [`ONCE`] as Compose labels one, going until it is dropped.
#[derive(Debug)]
pub(super) struct Going;

impl Going {
    /// The run, started.
    pub(super) fn started() -> Result<Self, String> {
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

/// Take the stack down and back it up while a run of a service on its schedule goes, holding
/// the backup to waiting for that run, saying so, and to being made once it ended.
///
/// # Panics
///
/// Where it does not wait, or is not made.
pub(super) fn backed_up_behind_a_run(core: &Core) {
    step(&core.run(&["down"], ""), "down before a backup");
    let mut going = Some(Going::started());
    assert!(
        going.as_ref().is_some_and(Result::is_ok),
        "no run to wait for: {going:?}"
    );
    let backed_up = core.heard(&["backup"], ("", &[]), &mut |line| {
        if line.contains(WAITING) {
            going = None;
        }
    });
    step(&backed_up, "a backup beside a run");
    assert!(
        going.is_none(),
        "the backup did not wait for the run:\n{}",
        backed_up.printed
    );
}
