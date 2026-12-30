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
use super::overhearing::{Resolver, ANSWERED, BENEATH};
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

/// What asks, again and again: a name nobody asked before of the engine's own resolver, a
/// connection to this machine at `$AT` on `$PORT`, and beside those, saying each time that it
/// tries, an address far off at `$FAR` in each way a program has.
const ASKS: &str = r#"while :; do
echo "tried $(date +%s)"
nc -z -w 1 "$FAR" 443
echo lost | nc -u -w 1 "$FAR" 53
ping -c 1 -W 1 "$FAR" >/dev/null 2>&1
done &
while :; do
nc -z -w 1 "$AT" "$PORT" && echo "connected $(date +%s)"
n=$((n + 1))
nslookup -type=a -timeout=1 "n$n-$RANDOM.$NAMED" 127.0.0.11 2>/dev/null | grep -q "$ANSWER" \
&& echo "answered $(date +%s)"
done"#;

/// What the names asked in one go are told apart by.
const NAMED: &str = "throughout";

/// The container looking at what answers on this machine.
const LOOKING: &str = "lemonfiber-arm-looking";

/// What each address and port of `$AT` answers a page asked without any sign-in.
const LOOKS: &str = r#"for at in $AT; do
( nc -z -w 1 "${at%:*}" "${at##*:}" && echo "$at answers: $(wget -T 2 -S -q -O - "http://$at/" 2>&1 \
| tr -d '\r' | tr '\n' ' ' | head -c 300)" ) &
done; wait"#;

/// Each address and port of this machine something listens on beyond loopback, those it
/// listens on everywhere at `outward`.
fn listened(outward: &str) -> Vec<String> {
    let listed = std::process::Command::new("ss").arg("-ltnH").output();
    let said = listed.map(|ran| String::from_utf8_lossy(&ran.stdout).into_owned());
    let mut every: Vec<String> = said
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_whitespace().nth(3)?.rsplit_once(':'))
        .filter(|(at, _)| !at.starts_with("127.") && !at.starts_with("[::1]"))
        .filter_map(|(at, port)| match at {
            "0.0.0.0" | "*" | "[::]" => Some(format!("{outward}:{port}")),
            four if !four.starts_with('[') => Some(format!("{}:{port}", four.split('%').next()?)),
            _ => None,
        })
        .collect();
    every.sort();
    every.dedup();
    every
}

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

/// The doctor's check of whether something on this machine answers name lookups.
const NAMES: &str = "services.guard-names";

/// What the doctor found by `check`, as `doctor` says it: its outcome and its summary.
fn found<'d>(doctor: &'d Ran, check: &str) -> Option<(&'d str, &'d str)> {
    let findings = doctor.said.pointer("/data/findings")?.as_array()?;
    let one = findings
        .iter()
        .find(|one| one.get("check").and_then(serde_json::Value::as_str) == Some(check))?;
    let outcome = one.pointer("/verdict/outcome")?.as_str()?;
    let said = one.get("verdict")?;
    let summary = said
        .get("summary")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    Some((outcome, summary))
}

/// The doctor held to saying where on this machine a resolver answers `guard`'s network, the
/// arm's own at `outward`; and `status` and the doctor held to saying that `guard`'s network is
/// not closed from its first moment while that is so, and to saying nothing of it where it is
/// `closed`.
fn kept_saying(core: &Core, (guard, outward): (&str, &str), closed: bool) {
    let status = core.run(&["status"], "");
    assert_eq!(said_alone(&status, guard), !closed, "{}", status.printed);
    let doctor = core.run(&["doctor"], "");
    let expected = if closed { "pass" } else { "warn" };
    let outcome = found(&doctor, CLOSED).map(|(outcome, _)| outcome);
    assert_eq!(outcome, Some(expected), "{}", doctor.printed);
    assert!(
        matches!(found(&doctor, NAMES), Some(("warn", said)) if said.contains(outward)),
        "{}",
        doctor.printed
    );
}

/// Whether `up`, a start or a status, said `guard`'s network is not closed before the guard
/// closes it.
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

/// A container called `name` in the network of `guard`, running `script` with `handed` in its
/// environment.
///
/// # Panics
///
/// Where the engine does not start it.
fn beside(guard: &str, name: &str, handed: &[(&str, String)], script: &str) {
    let network = format!("container:{}", container(guard));
    let handed: Vec<String> = handed
        .iter()
        .map(|(name, value)| format!("--env={name}={value}"))
        .collect();
    let mut args = vec!["run", "-d", "--name", name, "--network", network.as_str()];
    args.extend(handed.iter().map(String::as_str));
    args.extend([TOOLS, "sh", "-c", script]);
    let started = docker(&args);
    assert!(started.is_ok(), "{name}: {started:?}");
}

/// `client` held to running no program of its own for as long as `guard`, which `began` to
/// start then, is held up, while something in that network tries to get out; and what this
/// machine answers there meanwhile, printed.
///
/// # Panics
///
/// Where it runs one, was never seen waiting, or nothing tried.
fn waiting((guard, client): (&str, &str), began: Instant) {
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
    println!(
        "what this machine answered from {guard}'s network while it was held up:\n{}",
        docker(&["logs", LOOKING]).unwrap_or_else(|why| why)
    );
    let looked = docker(&["rm", "-fv", LOOKING]);
    assert!(looked.is_ok(), "{looked:?}");
}

/// What got out of `guard`'s network, printed and then held to nothing at all where it is
/// `closed`, and to something otherwise: `named` names asked on outside it, and `left` packets
/// that left this machine.
///
/// # Panics
///
/// Where it is not so.
fn got_out(guard: &str, (named, left): (usize, Result<u64, String>), closed: bool) {
    let said = docker(&["logs", ASKING]);
    let removed = docker(&["rm", "-fv", ASKING]);
    assert!(removed.is_ok(), "{removed:?}");
    let answered = said.map(|said| {
        said.lines()
            .filter(|one| one.starts_with("answered"))
            .count()
    });
    println!(
        "from {guard}'s network, closed: {closed}: names answered {answered:?}, names asked on \
         outside it {named}, packets that left this machine {left:?}"
    );
    assert!(answered.is_ok(), "{answered:?}");
    assert_eq!(
        answered == Ok(0),
        closed,
        "names answered in {guard}'s network"
    );
    assert_eq!(
        named == 0,
        closed,
        "names asked on outside {guard}'s network"
    );
    assert!(
        matches!(left, Ok(packets) if (packets == 0) == closed),
        "packets that left this machine from {guard}'s network"
    );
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
    resolver: &Resolver,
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
    let asks = [
        ("AT", outward.to_owned()),
        ("PORT", heard.port().to_string()),
        ("FAR", ROUTED.to_owned()),
        ("NAMED", format!("{NAMED}.{BENEATH}")),
        ("ANSWER", ANSWERED.to_string()),
    ];
    beside(guard, ASKING, &asks, ASKS);
    beside(
        guard,
        LOOKING,
        &[("AT", listened(outward).join(" "))],
        LOOKS,
    );
    let behind = docker(&["restart", "-t", "2", &container(client)]);
    assert!(behind.is_ok(), "{behind:?}");
    waiting((guard, client), began);

    let started = waited(STARTS_WITHIN, || {
        let programs = running(client);
        !programs.is_empty() && !programs.iter().any(|one| one.starts_with(WAITING))
    });
    assert!(started, "{client} never started: {:?}", running(client));
    got_out(guard, (resolver.seen(NAMED), leaving.counted()), closed);
    kept_saying(core, (guard, outward), closed);

    let gone = std::fs::remove_file(&overlay);
    assert!(gone.is_ok(), "{gone:?}");
    step(&core.approved_installs(&["up"]), "up as before");
}
