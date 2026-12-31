//! A seed behind another run says what it waits for, to a person and to a script alike, and
//! one told to end while it waits leaves the other run its stack.
//!
//! Asked of the binary itself, behind a pull that holds the stack for as long as a program it
//! started goes on.

use std::os::unix::process::ExitStatusExt as _;
use std::path::Path;
use std::process::{Child, Stdio};

use serde_json::Value;

use super::being_told_to_end_stops_what_was_started::{binary, in_time, machine, pulling, told};

/// The claim on that machine's stack.
fn claim(root: &Path) -> String {
    std::fs::read_to_string(root.join("config/lemonfiber/lifecycle.lock")).unwrap_or_default()
}

/// The binary seeding, asked with `more`, what it writes kept in `seed-said` and what it writes
/// to standard error in `seed-complained`.
fn seeding(root: &Path, more: &[&str]) -> std::io::Result<Child> {
    binary(root)
        .arg("seed")
        .args(more)
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(root.join("seed-said"))?)
        .stderr(std::fs::File::create(root.join("seed-complained"))?)
        .spawn()
}

/// What `file` on that machine holds.
fn held(root: &Path, file: &str) -> String {
    std::fs::read_to_string(root.join(file)).unwrap_or_default()
}

/// A pull that holds the stack, and a seed behind it asked with `more`, once it says it waits.
fn behind_a_pull(root: &Path, more: &[&str]) -> Option<(Child, Child)> {
    let pull = pulling(root);
    assert!(pull.is_ok(), "{pull:?}");
    assert!(in_time(|| root.join("begun").exists()));
    let seed = seeding(root, more);
    assert!(seed.is_ok(), "{seed:?}");
    let waits = in_time(|| held(root, "seed-said").contains("waiting for it to finish"));
    assert!(waits, "{}", held(root, "seed-complained"));
    pull.ok().zip(seed.ok())
}

/// The status `run` ends with, once it does.
fn ended(run: &mut Child) -> Option<std::process::ExitStatus> {
    let mut status = None;
    let _ = in_time(|| {
        status = run.try_wait().ok().flatten();
        status.is_some()
    });
    status
}

#[test]
fn a_person_is_told_what_a_seed_waits_for_and_when_it_waits_no_more() {
    let root = machine("seed-waits");
    let Some((mut pull, mut seed)) = behind_a_pull(&root, &[]) else {
        return;
    };

    let status = ended(&mut seed);

    let said = held(&root, "seed-said");
    assert!(status.is_some_and(|status| status.success()), "{said}");
    assert!(said.contains("(pull)"), "{said}");
    assert!(said.contains("taking the stack now"), "{said}");
    assert!(ended(&mut pull).is_some());
    assert_eq!(claim(&root), "", "the stack is held by nobody");
}

#[test]
fn a_script_reads_what_a_seed_waits_for_as_documents_and_the_seed_last() {
    let root = machine("seed-waits-json");
    let Some((mut pull, mut seed)) = behind_a_pull(&root, &["--json"]) else {
        return;
    };

    let status = ended(&mut seed);

    let said = held(&root, "seed-said");
    assert!(status.is_some_and(|status| status.success()), "{said}");
    let documents: Vec<Option<Value>> = said
        .lines()
        .map(|line| serde_json::from_str(line).ok())
        .collect();
    let kinds: Vec<&str> = documents
        .iter()
        .map(|one| one.as_ref()?.get("kind")?.as_str())
        .map(Option::unwrap_or_default)
        .collect();
    assert_eq!(kinds, ["start", "start", "seed"], "{said}");
    assert!(ended(&mut pull).is_some());
}

#[test]
fn a_seed_told_to_end_while_it_waits_leaves_the_other_run_its_stack() {
    let root = machine("seed-ended");
    let Some((mut pull, mut seed)) = behind_a_pull(&root, &[]) else {
        return;
    };

    assert!(told(seed.id(), "TERM"));

    let status = ended(&mut seed);
    assert_eq!(status.and_then(|status| status.signal()), Some(15));
    let stands = claim(&root);
    assert!(stands.starts_with(&pull.id().to_string()), "{stands}");
    assert!(ended(&mut pull).is_some());
    assert_eq!(claim(&root), "", "the stack is held by nobody");
}
