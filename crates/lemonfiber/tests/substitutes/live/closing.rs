//! An egress guard started slowly, as a busy machine starts one: held to letting nothing out as
//! the household from the first moment its network is there, where its manifest says where it
//! reads its last rules, and the client behind it to starting no program of its own before the
//! guard has closed that network.
//!
//! The guard is slowed through the operator's own overlay, then started again by the engine
//! alone, as after a crash or a restart of the machine, when no lemonfiber is there to order
//! anything. A program nothing holds back joins the guard's network at once and keeps asking
//! for a name and an address outside.

use std::path::Path;
use std::time::{Duration, Instant};

use lemonfiber_core::fence::WAITING;

use super::core::{Core, Ran};
use super::guarding::{docker, Heard, ROUTED, TOOLS};
use super::leaving::Leaving;
use super::{container, step, waited};

/// How long the guard's own program is held up.
const SLOWED: Duration = Duration::from_secs(8);

/// How long after the guard started its network is looked at, well within [`SLOWED`].
const LOOKED: Duration = Duration::from_secs(5);

/// How long the client may take to start its own program once the guard closed its network.
const STARTS_WITHIN: Duration = Duration::from_secs(3 * 60);

/// The doctor's check of whether a guard's network is closed from its first moment.
const CLOSED: &str = "services.guard-closed";

/// The container asking from inside the guard's network.
const ASKING: &str = "lemonfiber-arm-asking";

/// What asks, again and again: a name of the engine's own resolver, a connection to this
/// machine at `$AT` on `$PORT`, and beside those, saying each time that it tries, an address
/// far off at `$FAR` in each way a program has.
const ASKS: &str = r#"while :; do
echo "tried $(date +%s)"
nc -z -w 1 "$FAR" 443
echo lost | nc -u -w 1 "$FAR" 53
ping -c 1 -W 1 "$FAR" >/dev/null 2>&1
done &
while :; do
nc -z -w 1 "$AT" "$PORT" && echo "connected $(date +%s)"
nslookup -timeout=1 example.com 127.0.0.11 >/dev/null 2>&1 && echo "answered $(date +%s)"
done"#;

/// The command each process in `service`'s container runs.
fn running(service: &str) -> Vec<String> {
    docker(&["top", &container(service), "-eo", "pid,args"])
        .unwrap_or_default()
        .lines()
        .skip(1)
        .map(|line| {
            line.trim_start()
                .split_once(' ')
                .map_or(line, |(_, args)| args.trim())
                .to_owned()
        })
        .collect()
}

/// The overlay that has `guard` wait [`SLOWED`] before its image's own start.
///
/// # Errors
///
/// Where the engine does not say how it starts.
fn slowing(guard: &str) -> Result<String, String> {
    let said = docker(&[
        "inspect",
        "-f",
        "{{json .Config.Entrypoint}}",
        &container(guard),
    ])?;
    let own: Vec<String> = serde_json::from_str(&said).map_err(|why| why.to_string())?;
    let written = serde_json::json!({"services": {guard: {"entrypoint": [
        "/bin/sh",
        "-c",
        format!("sleep {}; exec {}", SLOWED.as_secs(), own.join(" ")),
    ]}}});
    Ok(written.to_string())
}

/// Whether the plugin checked out at `tree` says where its service `guard` reads its last
/// rules, which lemonfiber closes its network from the first moment by.
///
/// # Errors
///
/// Where its manifest does not read.
pub(super) fn names_last_rules(tree: &Path, guard: &str) -> Result<bool, String> {
    let at = tree.join("plugin.toml");
    let read = std::fs::read_to_string(&at).map_err(|why| format!("{}: {why}", at.display()))?;
    let manifest: toml::Table = toml::from_str(&read).map_err(|why| why.to_string())?;
    let services = manifest.get("service").and_then(toml::Value::as_array);
    Ok(services.into_iter().flatten().any(|service| {
        service.get("id").and_then(toml::Value::as_str) == Some(guard)
            && service.get("last_rules").is_some()
    }))
}

/// `status` and the doctor held to saying that `guard`'s network is not closed from its first
/// moment while that is so, and to saying nothing of it where it is `closed`.
fn kept_saying(core: &Core, guard: &str, closed: bool) {
    let status = core.run(&["status"], "");
    assert_eq!(said_alone(&status, guard), !closed, "{}", status.printed);
    let doctor = core.run(&["doctor"], "");
    let found = doctor
        .said
        .pointer("/data/findings")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .find(|one| one.get("check").and_then(serde_json::Value::as_str) == Some(CLOSED))
        .and_then(|one| one.pointer("/verdict/outcome")?.as_str());
    let expected = if closed { "pass" } else { "warn" };
    assert_eq!(found, Some(expected), "{}", doctor.printed);
}

/// Whether `up`, a start or a status, said `guard`'s network is not closed before the guard closes it.
fn said_alone(up: &Ran, guard: &str) -> bool {
    let documents = match &up.said {
        serde_json::Value::Array(documents) => documents.as_slice(),
        one => std::slice::from_ref(one),
    };
    documents
        .iter()
        .filter_map(|one| one.pointer("/data/guarded_alone")?.as_array())
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .any(|said| said.contains(guard))
}

/// `guard`, slowed and started again by the engine, and `client` held to waiting for it, while
/// another container in that network tries to get out throughout: where `closed`, no packet of
/// that network leaves this machine, and otherwise some do and lemonfiber keeps saying that it
/// does not close it. `heard` listens at `outward`, this machine's own address.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub(super) fn held(
    core: &Core,
    (guard, client): (&str, &str),
    (heard, outward): (&Heard, &str),
    closed: bool,
) {
    super::lying::told();
    let overlay = lemonfiber_core::overlay::at(&core.paths().env_file());
    let slowed = slowing(guard).and_then(|text| {
        std::fs::write(&overlay, text).map_err(|why| format!("{}: {why}", overlay.display()))
    });
    assert!(slowed.is_ok(), "{slowed:?}");
    let up = core.approved_installs(&["up"]);
    step(&up, "up with the guard slowed");
    assert_eq!(
        said_alone(&up, guard),
        !closed,
        "what the start said of {guard}'s network:\n{}",
        up.printed
    );

    let leaving = Leaving::counting(guard, ROUTED);
    assert!(leaving.is_ok(), "{:?}", leaving.as_ref().err());
    let Ok(leaving) = leaving else {
        return;
    };
    let again = docker(&["restart", "-t", "2", &container(guard)]);
    let began = Instant::now();
    assert!(again.is_ok(), "{again:?}");
    let asking = docker(&[
        "run",
        "-d",
        "--name",
        ASKING,
        "--network",
        &format!("container:{}", container(guard)),
        "-e",
        &format!("AT={outward}"),
        "-e",
        &format!("PORT={}", heard.port()),
        "-e",
        &format!("FAR={ROUTED}"),
        TOOLS,
        "sh",
        "-c",
        ASKS,
    ]);
    assert!(asking.is_ok(), "{asking:?}");
    let behind = docker(&["restart", "-t", "2", &container(client)]);
    assert!(behind.is_ok(), "{behind:?}");
    let mut looked = 0;
    while began.elapsed() < LOOKED {
        let programs = running(client);
        assert!(
            programs.iter().all(|one| one.starts_with(WAITING)),
            "{client} runs {programs:?} while {guard} has not closed its network"
        );
        looked += usize::from(!programs.is_empty());
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(looked > 0, "{client} was never seen waiting");
    let tried = docker(&["logs", ASKING]);
    assert!(
        matches!(&tried, Ok(said) if said.contains("tried")),
        "nothing tried to get out while {guard} was held up: {tried:?}"
    );

    let started = waited(STARTS_WITHIN, || {
        let programs = running(client);
        !programs.is_empty() && !programs.iter().any(|one| one.starts_with(WAITING))
    });
    assert!(started, "{client} never started: {:?}", running(client));
    let said = docker(&["logs", ASKING]);
    let removed = docker(&["rm", "-fv", ASKING]);
    assert!(removed.is_ok(), "{removed:?}");
    assert!(
        matches!(&said, Ok(said) if !closed || !said.contains("answered")),
        "a name was looked up outside {guard}'s tunnel: {said:?}"
    );
    let left = leaving.counted();
    assert!(
        matches!(left, Ok(packets) if (packets == 0) == closed),
        "{left:?} packets left this machine from {guard}'s network, which is closed: {closed}"
    );
    println!("packets that left this machine from {guard}'s network: {left:?}, closed: {closed}");
    kept_saying(core, guard, closed);

    let gone = std::fs::remove_file(&overlay);
    assert!(gone.is_ok(), "{gone:?}");
    step(&core.approved_installs(&["up"]), "up as before");
}
