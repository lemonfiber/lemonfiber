//! An egress guard started slowly, as a busy machine starts one: held to letting nothing out as
//! the household from the first moment its network is there, and the client behind it to
//! starting no program of its own before the guard has closed that network.
//!
//! The guard is slowed through the operator's own overlay, then started again by the engine
//! alone, as after a crash or a restart of the machine, when no lemonfiber is there to order
//! anything. A program nothing holds back joins the guard's network at once and keeps asking
//! for a name and an address outside.

use std::net::IpAddr;
use std::time::{Duration, Instant};

use lemonfiber_core::fence::WAITING;

use super::core::Core;
use super::guarding::{docker, Heard, TOOLS};
use super::{container, step, waited};

/// How long the guard's own program is held up.
const SLOWED: Duration = Duration::from_secs(8);

/// How long after the guard started its network is looked at, well within [`SLOWED`].
const LOOKED: Duration = Duration::from_secs(5);

/// How long the client may take to start its own program once the guard closed its network.
const STARTS_WITHIN: Duration = Duration::from_secs(3 * 60);

/// The container asking from inside the guard's network.
const ASKING: &str = "lemonfiber-arm-asking";

/// What asks: a name of the engine's own resolver and a connection to `$AT` on `$PORT`, again
/// and again.
const ASKS: &str = r#"while :; do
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

/// `guard`, slowed and started again by the engine, held to letting nothing out but through
/// the tunnel, from `tunnelled`, and `client` to waiting for it: `heard` listens at `outward`.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub(super) fn held(
    core: &Core,
    (guard, client): (&str, &str),
    (heard, outward): (&Heard, &str),
    tunnelled: Option<IpAddr>,
) {
    super::lying::told();
    let overlay = lemonfiber_core::overlay::at(&core.paths().env_file());
    let slowed = slowing(guard).and_then(|text| {
        std::fs::write(&overlay, text).map_err(|why| format!("{}: {why}", overlay.display()))
    });
    assert!(slowed.is_ok(), "{slowed:?}");
    step(&core.approved_installs(&["up"]), "up with the guard slowed");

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

    let started = waited(STARTS_WITHIN, || {
        let programs = running(client);
        !programs.is_empty() && !programs.iter().any(|one| one.starts_with(WAITING))
    });
    assert!(started, "{client} never started: {:?}", running(client));
    let said = docker(&["logs", ASKING]);
    let removed = docker(&["rm", "-fv", ASKING]);
    assert!(removed.is_ok(), "{removed:?}");
    assert!(
        matches!(&said, Ok(said) if !said.contains("answered")),
        "a name was looked up outside {guard}'s tunnel: {said:?}"
    );
    let from = heard.sources();
    assert!(
        from.iter().all(|one| Some(*one) == tunnelled),
        "{outward} was reached from {from:?}, not through the tunnel alone"
    );

    let gone = std::fs::remove_file(&overlay);
    assert!(gone.is_ok(), "{gone:?}");
    step(&core.approved_installs(&["up"]), "up as before");
}
