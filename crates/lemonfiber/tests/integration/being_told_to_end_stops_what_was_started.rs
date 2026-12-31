//! A run told to end stops everything it started before it gives the stack back.
//!
//! Asked of the binary itself, since only a process can be told to end: it pulls through a
//! program standing where `docker` would, which starts another that goes on for longer.

use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use lemonfiber_fixtures::scratch::Scratch;

/// The binary Cargo built for this test.
const BINARY: &str = env!("CARGO_BIN_EXE_lemonfiber");

/// How long anything here is waited for.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long the program that was started goes on for.
pub(crate) const GOES_ON: Duration = Duration::from_secs(4);

/// The description of a stack that runs nothing.
const STACK: &str = include_str!("../fixtures/quiet-stack.toml");

/// That stack's files.
const COMPOSE: &str = include_str!("../fixtures/quiet-stack/compose.yaml");
const FRAGMENT: &str = include_str!("../fixtures/quiet-stack/fragments/tv.yaml");

/// A machine whose `docker` starts a program that says it began, by the number of `docker`, goes on for [`GOES_ON`] and
/// says it went on.
pub(crate) fn machine(named: &str) -> Scratch {
    let root = Scratch::unmade(&format!("told-to-end-{named}"));
    for dir in ["bin", "config", "data", "home", "stack/fragments"] {
        assert!(std::fs::create_dir_all(root.join(dir)).is_ok(), "{dir}");
    }
    let docker = format!(
        "#!/bin/sh\ncase \" $* \" in *\" pull \"*)\n\
         (echo $$ > '{at}/begun'; sleep {goes_on}; echo on > '{at}/went-on') &\nwait;;\nesac\n",
        at = root.path().display(),
        goes_on = GOES_ON.as_secs(),
    );
    for (file, held) in [
        ("stack/stack.toml", STACK),
        ("stack/compose.yaml", COMPOSE),
        ("stack/fragments/tv.yaml", FRAGMENT),
        ("bin/docker", docker.as_str()),
    ] {
        assert!(std::fs::write(root.join(file), held).is_ok(), "{file}");
    }
    let runs = std::fs::Permissions::from_mode(0o755);
    assert!(std::fs::set_permissions(root.join("bin/docker"), runs).is_ok());
    root
}

/// The binary on that machine.
pub(crate) fn binary(root: &Path) -> Command {
    let mut binary = Command::new(BINARY);
    binary
        .arg("--stack-dir")
        .arg(root.join("stack"))
        .arg("--config-dir")
        .arg(root.join("config"))
        .arg("--data-dir")
        .arg(root.join("data"))
        .env_clear()
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", root.join("bin").display()),
        )
        .env("HOME", root.join("home"))
        .current_dir(root);
    binary
}

/// The binary pulling what that machine's stack needs.
pub(crate) fn pulling(root: &Path) -> std::io::Result<Child> {
    let said = std::fs::File::create(root.join("said"))?;
    binary(root)
        .args(["pull", "tv"])
        .stdin(Stdio::null())
        .stdout(said.try_clone()?)
        .stderr(said)
        .spawn()
}

/// Whether `holds` comes to be true while it is waited for.
pub(crate) fn in_time(mut holds: impl FnMut() -> bool) -> bool {
    let began = Instant::now();
    while began.elapsed() < PATIENCE {
        if holds() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Send the signal called `name` to the process `pid`.
pub(crate) fn told(pid: u32, name: &str) -> bool {
    Command::new("kill")
        .args(["-s", name, &pid.to_string()])
        .status()
        .is_ok_and(|status| status.success())
}

/// The run told to end by the signal `name`, numbered `number`, leaves nothing of what it
/// started, holds the stack no more, and ends by that signal.
fn ends_by(name: &str, number: i32) {
    let root = machine(name);
    let (begun, went_on) = (root.join("begun"), root.join("went-on"));
    let lock: PathBuf = root.join("config/lemonfiber/lifecycle.lock");
    let run = pulling(&root);
    assert!(run.is_ok(), "{run:?}");
    let Ok(mut run) = run else { return };
    let started = in_time(|| begun.exists() || run.try_wait().is_ok_and(|over| over.is_some()));
    let said = std::fs::read_to_string(root.join("said")).unwrap_or_default();
    assert!(started && begun.exists(), "the pull began: {said}");
    assert!(lock.exists(), "and holds the stack: {said}");

    assert!(told(run.id(), name));

    let mut ended = None;
    assert!(in_time(|| {
        ended = run.try_wait().ok().flatten();
        ended.is_some()
    }));
    assert_eq!(ended.and_then(|status| status.signal()), Some(number));
    assert!(!lock.exists(), "the stack is held by nobody");
    let said = std::fs::read_to_string(root.join("said")).unwrap_or_default();
    assert!(said.contains("Press Ctrl-C again"), "{said}");
    std::thread::sleep(GOES_ON + Duration::from_secs(1));
    assert!(!went_on.exists(), "what the run started went on after it");
}

#[test]
fn a_run_told_to_end_stops_what_it_started_and_gives_the_stack_back() {
    ends_by("TERM", 15);
}

#[test]
fn a_run_that_is_interrupted_stops_what_it_started_and_gives_the_stack_back() {
    ends_by("INT", 2);
}
