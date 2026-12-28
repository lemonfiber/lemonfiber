//! Every plugin the bundle offers that no arm installs, installed on a stack this build
//! set up, one after the other, each taken off again before the next.

use super::core::{uninstalled, Core};
use super::{services_of, started, waited_every, Duration, TORRENT};

/// The forms the stack is started with: finding releases and downloading them.
const FORMS: &[&str] = &["hunt"];

/// How long the registry of an image may take to hand it over.
const ANSWERED_WITHIN: Duration = Duration::from_secs(3 * 60);

/// How often a registry that did not answer is asked again.
const ASKED_EVERY: Duration = Duration::from_secs(30);

/// What a registry that answered says of an image it does not hand over.
const NOT_HELD: [&str; 4] = ["manifest unknown", ": not found", "denied", "unauthorized"];

/// Why a plugin was not installed and taken off again.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Fault {
    /// It cannot be installed as the bundle offers it, or not be taken off again.
    Plugin(String),
    /// A registry its images come from did not answer.
    Outside(String),
}

/// What `docker` came to with `args`: nothing where it succeeded, or what it said.
fn docker(args: &[&str]) -> Result<(), String> {
    let output = std::process::Command::new("docker")
        .args(args)
        .output()
        .map_err(|why| why.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
}

/// What a registry's refusal `said` for `image` faults.
fn faulted(image: &str, said: &str) -> Fault {
    let why = format!("{image}: {said}");
    if NOT_HELD.iter().any(|one| said.contains(one)) {
        Fault::Plugin(why)
    } else {
        Fault::Outside(why)
    }
}

/// Every image among `services`, at the digest it is pinned at, once each.
fn images(services: &[toml::Value]) -> Vec<String> {
    let mut images: Vec<String> = services
        .iter()
        .filter_map(|service| {
            let said = |field: &str| service.get(field).and_then(toml::Value::as_str);
            Some(format!("{}@{}", said("image")?, said("digest")?))
        })
        .collect();
    images.sort();
    images.dedup();
    images
}

/// Each image of `plugin` asked for with `asking`, a registry that does not answer asked
/// again for [`ANSWERED_WITHIN`].
///
/// # Errors
///
/// The first image that was not handed over.
fn handed_over(plugin: &str, asking: &[&str]) -> Result<(), Fault> {
    for image in images(&services_of(plugin)) {
        let args: Vec<&str> = asking.iter().copied().chain([image.as_str()]).collect();
        let mut came_to = Ok(());
        waited_every(ANSWERED_WITHIN, ASKED_EVERY, || {
            came_to = docker(&args).map_err(|said| faulted(&image, &said));
            !matches!(came_to, Err(Fault::Outside(_)))
        });
        came_to?;
    }
    Ok(())
}

/// Whether `core` lists `plugin` as installed.
fn lists(core: &Core, plugin: &str) -> bool {
    let listed = core.run(&["plugin", "installed"], "");
    listed.succeeded && uninstalled(&[plugin.to_owned()], &listed.said).is_empty()
}

/// Where a removal says whether it took the plugin off.
const REMOVED: &str = "/data/removal/removed";

/// `plugin` taken off `core` again. A removal that leaves what the plugin's services wrote
/// themselves ends as one that left something, and has taken it off.
///
/// # Errors
///
/// Where the removal did not say it took it off, or left it listed.
fn taken_off(core: &Core, plugin: &str) -> Result<(), Fault> {
    let removed = core.agreed(&["plugin", "remove", plugin]);
    if says_removed(&removed.said) && !lists(core, plugin) {
        return Ok(());
    }
    Err(Fault::Plugin(format!(
        "it was installed and could not be taken off again:\n{}",
        removed.printed
    )))
}

/// Whether `said`, one document or several, says the plugin was taken off.
fn says_removed(said: &serde_json::Value) -> bool {
    match said {
        serde_json::Value::Array(documents) => documents.iter().any(says_removed),
        one => one.pointer(REMOVED) == Some(&serde_json::Value::Bool(true)),
    }
}

/// `plugin` installed by its name on `core`, and taken off again.
///
/// # Errors
///
/// What kept it from being installed or taken off.
fn tried(core: &Core, plugin: &str) -> Result<(), Fault> {
    handed_over(plugin, &["pull", "--quiet"])?;
    let installed = core.approved_installs(&["plugin", "install", plugin]);
    let listed = lists(core, plugin);
    let off = if listed {
        taken_off(core, plugin)
    } else {
        Ok(())
    };
    if installed.succeeded && listed {
        return off;
    }
    handed_over(plugin, &["manifest", "inspect"])?;
    Err(Fault::Plugin(installed.printed))
}

/// `faults` as the run ends on them, each named with its plugin, those of a plugin apart
/// from those of a registry that did not answer.
fn told(faults: &[(String, Fault)]) -> String {
    let (outside, plugins): (Vec<_>, Vec<_>) = faults
        .iter()
        .partition(|(_, fault)| matches!(fault, Fault::Outside(_)));
    plugins
        .into_iter()
        .chain(outside)
        .map(|(plugin, fault)| match fault {
            Fault::Plugin(why) => format!("{plugin} cannot be installed:\n{why}\n"),
            Fault::Outside(why) => {
                format!("{plugin} was not judged, since a registry did not answer:\n{why}\n")
            }
        })
        .collect()
}

/// Each of `plugins` installed on one stack beneath `root` and taken off again, one after
/// the other.
///
/// # Panics
///
/// Where the stack does not start, or once every plugin was tried and one was not
/// installed, naming each.
pub fn run(root: &std::path::Path, plugins: &[String]) {
    if plugins.is_empty() {
        return;
    }
    let Some(core) = started(root, FORMS, TORRENT.protocol, &[]) else {
        return;
    };
    let faults: Vec<(String, Fault)> = plugins
        .iter()
        .filter_map(|plugin| Some((plugin.clone(), tried(&core, plugin).err()?)))
        .collect();
    assert!(faults.is_empty(), "{}", told(&faults));
    println!("installed and taken off again: {}", plugins.join(", "));
}

#[test]
fn an_image_a_registry_does_not_hold_is_the_plugins_fault_and_silence_is_not() {
    for said in [
        "Error response from daemon: manifest unknown",
        "failed to resolve reference: docker.io/a/b@sha256:0: not found",
        "error from registry: denied",
    ] {
        assert!(matches!(faulted("a/b", said), Fault::Plugin(_)), "{said}");
    }
    for said in [
        "dial tcp: lookup ghcr.io: no such host",
        "toomanyrequests: You have reached your unauthenticated pull rate limit.",
        "net/http: request canceled while waiting for connection",
    ] {
        assert!(matches!(faulted("a/b", said), Fault::Outside(_)), "{said}");
    }
}

#[test]
fn a_run_names_each_plugin_that_failed_apart_from_a_registry_that_did_not_answer() {
    let told = told(&[
        ("ntfy".to_owned(), Fault::Outside("no such host".to_owned())),
        ("autobrr".to_owned(), Fault::Plugin("PLUGIN-7".to_owned())),
    ]);
    assert_eq!(
        told,
        "autobrr cannot be installed:\nPLUGIN-7\nntfy was not judged, since a registry did not answer:\nno such host\n"
    );
}

#[test]
fn an_image_two_services_share_is_asked_for_once() {
    let service = |image: &str| {
        toml::Value::Table(toml::Table::from_iter([
            ("image".to_owned(), image.into()),
            ("digest".to_owned(), "sha256:0".into()),
        ]))
    };
    assert_eq!(
        images(&[service("b"), service("a"), service("b")]),
        ["a@sha256:0", "b@sha256:0"]
    );
}

#[test]
fn a_removal_is_read_from_what_it_says_among_what_it_streamed() {
    let removal = |removed: bool| serde_json::json!({"kind": "plugins", "data": {"removal": {"removed": removed, "went_back": {"left": [{}]}}}});
    let streamed = serde_json::json!([{"kind": "start", "data": "removing it"}, removal(true)]);
    assert!(says_removed(&streamed));
    assert!(!says_removed(&removal(false)));
    assert!(!says_removed(&serde_json::Value::Null));
}
