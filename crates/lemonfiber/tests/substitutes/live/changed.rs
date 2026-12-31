//! A proxy whose configuration somebody changed by hand, brought back over the proxy as it
//! runs: a seed leaves the file alone and says how to go on, and that taken as it is said,
//! the household's address answers again and what somebody wrote is kept.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::applied::{printed, ROUTES};
use super::core::Core;
use super::{container, step, waited};

/// Where the proxy reads its configuration in its container.
const CONFIGURATION: &str = "/etc/caddy";

/// The files the routes are written to.
const WRITTEN: [&str; 2] = ["caddy.json", "routing.json"];

/// What somebody writes in place of the domain, which answers nowhere.
const ELSEWHERE: &str = "elsewhere.invalid";

/// How long the proxy is given to serve what it was started with.
const SERVING: Duration = Duration::from_secs(90);

/// Change the names `proxy` serves under `domain`, and bring them back as lemonfiber says to,
/// `reached` asking for the household's address.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn brought_back(
    core: &Core,
    proxy: &str,
    domain: &str,
    reached: &dyn Fn() -> Result<(), String>,
) {
    let before = reached();
    assert!(before.is_ok(), "{before:?}");
    let changed = changed(proxy, domain);
    assert!(changed.is_ok(), "{changed:?}");
    assert!(
        waited(SERVING, || reached().is_err()),
        "{proxy} still answers as before"
    );

    let seeded = core.run(&["seed"], "");
    step(&seeded, "seed over a changed proxy");
    let left = wired(&seeded.said, ROUTES);
    let said = match left.as_slice() {
        [(state, reason)] if state == "left-off" => reason.as_str(),
        _ => unreachable!("the proxy came to {left:?}:\n{}", seeded.printed),
    };
    assert!(reached().is_err(), "a seed wrote over the changed file");

    let went = gone_on(said);
    assert!(went.is_ok(), "{said}: {went:?}");
    let again = core.run(&["seed"], "");
    step(&again, "seed once the files are set aside");
    assert!(
        waited(SERVING, || reached().is_ok()),
        "{:?}\n{}",
        reached(),
        again.printed
    );
    let kept = went.unwrap_or_default();
    for file in WRITTEN {
        let text = std::fs::read_to_string(kept.join(file)).unwrap_or_default();
        assert!(text.contains(ELSEWHERE), "{file} is not kept: {text}");
    }
}

/// The state and the reason of each connection called `name` in what a seed `said`.
fn wired(said: &serde_json::Value, name: &str) -> Vec<(String, String)> {
    let text = |wiring: &serde_json::Value, at: &str| {
        let held = wiring.pointer(at).and_then(serde_json::Value::as_str);
        held.unwrap_or_default().to_owned()
    };
    said.pointer("/data/wirings")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|wiring| text(wiring, "/connection") == name)
        .map(|wiring| (text(wiring, "/state/state"), text(wiring, "/state/reason")))
        .collect()
}

/// Every name under `domain` in the files of `proxy` written as one elsewhere, and the proxy
/// started again on them.
///
/// # Errors
///
/// What could not be done.
fn changed(proxy: &str, domain: &str) -> Result<(), String> {
    let mounted = format!(
        "{{{{range .Mounts}}}}{{{{if eq .Destination \"{CONFIGURATION}\"}}}}{{{{.Source}}}}{{{{end}}}}{{{{end}}}}"
    );
    let name = container(proxy);
    let at = printed("docker", &["inspect", "--format", &mounted, &name])?;
    for file in WRITTEN {
        let path = Path::new(at.trim()).join(file);
        let said = |why: std::io::Error| format!("{}: {why}", path.display());
        let text = std::fs::read_to_string(&path).map_err(said)?;
        if !text.contains(domain) {
            return Err(format!("{} names nothing under {domain}", path.display()));
        }
        std::fs::write(&path, text.replace(domain, ELSEWHERE)).map_err(said)?;
    }
    printed("docker", &["restart", &name]).map(drop)
}

/// The command `said` names run in the stack directory it names, and where it keeps the files.
///
/// # Errors
///
/// What `said` does not name, or that the command failed.
fn gone_on(said: &str) -> Result<PathBuf, String> {
    let command = said.rsplit('`').nth(1).unwrap_or_default();
    let stack = said
        .rsplit_once("The stack directory is ")
        .and_then(|(_, at)| at.strip_suffix('.'))
        .ok_or("it names no stack directory")?;
    let kept = command
        .strip_prefix("mkdir ")
        .and_then(|rest| rest.split(' ').next())
        .ok_or("it names no command that sets the files aside")?;
    let ended = Command::new("sh")
        .args(["-c", command])
        .current_dir(stack)
        .status()
        .map_err(|why| why.to_string())?;
    if ended.success() {
        Ok(Path::new(stack).join(kept))
    } else {
        Err(format!("`{command}` ended with {ended}"))
    }
}
