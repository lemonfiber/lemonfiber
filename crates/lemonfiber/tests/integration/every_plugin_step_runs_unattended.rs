//! Every step of taking a plugin on, run with nobody at the terminal.
//!
//! Fetching a manifest from where it lives, validating it, proving what it claims and
//! rehearsing its install are each a plain subcommand, and the answer each gives is an
//! exit status a script can branch on. Asked of the command rather than of a function:
//! whether something waits for a person is decided by the process, and only a real
//! process with nothing on its input can show that it does not.
//!
//! Every run has its input closed, its environment emptied and a machine of its own, so
//! a step that stopped to ask would fail here on end-of-input rather than pass on
//! somebody's terminal, and no answer depends on whose machine it ran on.

use std::path::{Path, PathBuf};
use std::process::Stdio;

/// The binary Cargo built for this test.
const BINARY: &str = env!("CARGO_BIN_EXE_lemonfiber");

/// A plugin that claims a core capability, with the two recordings that answer it.
const MANIFEST: &str = r#"
schema_version = 1

[plugin]
id          = "kavita"
name        = "Kavita"
version     = "1.0.0"
description = "Reads comics in a browser"
without_it  = "Comics stay folders of images"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "kavita"
name        = "Kavita"
image       = "example.invalid/kavita"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
port        = 5000
bind        = "lan"
criticality = "enhancing"
provides    = ["media.serve"]

[[claim]]
capability = "media.serve"

[[claim.probe]]
id      = "guarded"
request = { method = "GET", path = "/api/series" }
expect  = { status = 401 }
fixture = "fixtures/guarded.json"

[[claim.probe]]
id      = "catalogue"
request = { method = "GET", path = "/api/series" }
expect  = { status = 200, json_has_keys = ["content"] }
fixture = "fixtures/catalogue.json"
"#;

/// One recorded answer, with whatever status and body it recorded.
fn recording(status: u16, body: &str) -> String {
    format!(
        r#"{{"recorded_from": "example.invalid/kavita@sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945",
            "note": "recorded for this test",
            "request": {{"method": "GET", "path": "/api/series"}},
            "response": {{"status": {status}, "json": {body}}}}}"#
    )
}

/// A machine of its own, with a plugin source on it holding this manifest, and the
/// catalogue recorded as answering with this status.
fn machine(named: &str, manifest: &str, recorded: u16) -> lemonfiber_fixtures::scratch::Scratch {
    let root = lemonfiber_fixtures::scratch::Scratch::unmade(&format!("unattended-{named}"));
    for dir in ["source/fixtures", "config", "data", "empty"] {
        let _ = std::fs::create_dir_all(root.join(dir));
    }
    let _ = std::fs::write(root.join("source/plugin.toml"), manifest);
    let _ = std::fs::write(
        root.join("source/fixtures/guarded.json"),
        recording(401, "null"),
    );
    let _ = std::fs::write(
        root.join("source/fixtures/catalogue.json"),
        recording(recorded, r#"{"content": []}"#),
    );
    root
}

/// Run one step on that machine with nobody there, and say how it ended.
///
/// `None` is a run that did not end with a status at all — killed, or crashed — which
/// is never a meaningful answer and is failed as one.
fn unattended(root: &Path, argv: &[&str]) -> Option<i32> {
    std::process::Command::new(BINARY)
        // The stack this binary carries rather than one of this test's making: a
        // rehearsal states what the install would do to the stack's own wiring, and a
        // directory with no stack in it is a machine the install could not run on.
        .arg("--config-dir")
        .arg(root.join("config"))
        .arg("--data-dir")
        .arg(root.join("data"))
        .args(argv)
        .env_clear()
        .env("PATH", "")
        .env("HOME", root)
        .current_dir(root)
        .stdin(Stdio::null())
        .output()
        .ok()
        .and_then(|ran| ran.status.code())
}

/// Every file on the machine outside the plugin's own source, which is what a step
/// that promises to write nothing has to leave empty.
fn written(root: &Path) -> Vec<PathBuf> {
    ["config", "data"]
        .iter()
        .flat_map(|dir| {
            std::fs::read_dir(root.join(dir))
                .into_iter()
                .flatten()
                .flatten()
        })
        .map(|entry| entry.path())
        .collect()
}

/// Each step answers, with a status that says which way it went, and none of them
/// waits for anybody.
///
/// Both answers for each: a status that could only ever be zero, or only ever not,
/// would be a status nothing could branch on.
#[test]
fn each_step_answers_with_a_status_and_nobody_at_the_terminal() {
    let refused = format!("{MANIFEST}\n[requires]\ncapabilities = [\"service.add\"]\n");
    // One run of `claims` fetches, validates and proves at once, so it holds for all
    // three; what tells the three apart is which way each one fails.
    let steps: [(&str, &str, u16, &[&str], bool); 6] = [
        (
            "fetching, validating and proving",
            MANIFEST,
            200,
            &["plugin", "claims", "source"],
            true,
        ),
        (
            "fetching from where nothing is",
            MANIFEST,
            200,
            &["plugin", "claims", "empty"],
            false,
        ),
        (
            "validating what the build refuses",
            &refused,
            200,
            &["plugin", "claims", "source"],
            false,
        ),
        (
            "proving what its recording refutes",
            MANIFEST,
            404,
            &["plugin", "claims", "source"],
            false,
        ),
        (
            "rehearsing",
            MANIFEST,
            200,
            &["plugin", "install", "--dry-run", "./source"],
            true,
        ),
        (
            "rehearsing what the build refuses",
            &refused,
            200,
            &["plugin", "install", "--dry-run", "./source"],
            false,
        ),
    ];

    for (step, manifest, recorded, argv, holds) in steps {
        let root = machine(&step.replace(' ', "-"), manifest, recorded);
        let ended = unattended(&root, argv);
        assert!(
            ended.is_some(),
            "{step} did not end with a status: {ended:?}"
        );
        assert_eq!(
            ended == Some(0),
            holds,
            "{step} ended with {ended:?}, where a script would branch the other way"
        );
    }
}

/// A rehearsal is the one step here that describes a write, so it is the one worth
/// checking wrote nothing: an install rehearsed from a script is a script that was
/// promised it could look first.
#[test]
fn a_rehearsed_install_leaves_the_machine_as_it_found_it() {
    let root = machine("rehearsed", MANIFEST, 200);

    assert_eq!(
        unattended(&root, &["plugin", "install", "--dry-run", "./source"]),
        Some(0)
    );
    assert_eq!(written(&root), Vec::<PathBuf>::new(), "nothing was written");
}

/// A plugin with nothing to prove and nothing to claim, which is what an install can
/// finish against with no instance of the software anywhere: its proofs hold because it
/// declares none, and the stack's own checks are held against themselves.
#[cfg(unix)]
fn plain() -> String {
    MANIFEST
        .split("[[claim]]")
        .next()
        .unwrap_or_default()
        .replace("provides    = [\"media.serve\"]\n", "")
}

/// A machine with the stack this binary carries, its guards already moved onto their
/// plugins, and a container engine that agrees to everything, so the verbs that act can
/// be seen acting from start to finish.
///
/// The engine is a script rather than a real one, and that is enough for the question
/// here — whether each verb reaches its end with nobody present and says how it went —
/// because what it would have started is proved elsewhere, by the verbs' own tests.
#[cfg(unix)]
pub(crate) fn engine_agreeing(named: &str) -> lemonfiber_fixtures::scratch::Scratch {
    use std::os::unix::fs::PermissionsExt as _;

    let root = lemonfiber_fixtures::scratch::Scratch::unmade(&format!("unattended-verbs-{named}"));
    for dir in ["bin", "source", "next", "config", "data"] {
        let _ = std::fs::create_dir_all(root.join(dir));
    }
    let _ = std::fs::write(root.join("bin/docker"), "#!/bin/sh\nexit 0\n");
    let _ = std::fs::set_permissions(
        root.join("bin/docker"),
        std::fs::Permissions::from_mode(0o755),
    );
    let mut register = lemonfiber_core::plugin::Register::empty();
    for guard in lemonfiber_testing::guards::both_installed() {
        let _ = register.record(guard);
    }
    let kept =
        lemonfiber_core::config::paths::Paths::rooted(&root.join("config"), &root.join("data"))
            .plugins();
    let _ = std::fs::create_dir_all(kept.parent().unwrap_or(&kept));
    let _ = std::fs::write(&kept, register.to_json().unwrap_or_default());
    let _ = std::fs::write(root.join("source/plugin.toml"), plain());
    let _ = std::fs::write(
        root.join("next/plugin.toml"),
        plain().replace("version     = \"1.0.0\"", "version     = \"1.1.0\""),
    );
    root
}

/// One verb on that machine, with nobody there: how it ended, what it said, and what it
/// said went wrong.
#[cfg(unix)]
pub(crate) fn ran(root: &Path, argv: &[&str]) -> (Option<i32>, String, String) {
    std::process::Command::new(BINARY)
        .arg("--config-dir")
        .arg(root.join("config"))
        .arg("--data-dir")
        .arg(root.join("data"))
        .args(argv)
        .env_clear()
        .env("PATH", root.join("bin"))
        .env("HOME", root)
        .current_dir(root)
        .stdin(Stdio::null())
        .output()
        .map_or((None, String::new(), String::new()), |ran| {
            (
                ran.status.code(),
                String::from_utf8_lossy(&ran.stdout).into_owned(),
                String::from_utf8_lossy(&ran.stderr).into_owned(),
            )
        })
}

/// The name a reading of this verb goes by, read the way a script reads it: asked with
/// no offer, as a document. What it is about to take away is said first, on a line of
/// its own, so the document is the last line.
#[cfg(unix)]
fn offered(root: &Path, argv: &[&str]) -> String {
    let asked: Vec<&str> = std::iter::once("--json")
        .chain(argv.iter().copied())
        .collect();
    let (_, said, _) = ran(root, &asked);
    said.lines()
        .last()
        .and_then(|document| serde_json::from_str::<serde_json::Value>(document).ok())
        .and_then(|read| {
            read.pointer("/data/agreement")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

/// How one step is asked: as it is, or answering the offer its own reading gave.
#[cfg(unix)]
#[derive(Clone, Copy)]
enum Asking {
    /// The command as written.
    AsIs,
    /// The command again with `--offer`, naming what a reading of it answered with.
    Answering,
}

/// Installing, rehearsing, updating and removing each run to their end with nobody at
/// the terminal, and each ends with a status a script can branch on — shown both ways,
/// in the order an operator would meet them. A script acts the way a person does: it
/// reads first, and answers the offer the reading named.
#[cfg(unix)]
#[test]
fn each_verb_runs_to_its_end_with_nobody_at_the_terminal() {
    let root = engine_agreeing("lifecycle");
    let steps: [(&str, &[&str], Asking, bool); 11] = [
        (
            "removing what is not installed",
            &["plugin", "remove", "kavita"],
            Asking::AsIs,
            false,
        ),
        (
            "updating what is not installed",
            &["plugin", "update", "kavita", "./next"],
            Asking::AsIs,
            false,
        ),
        (
            "rehearsing the install",
            &["plugin", "install", "--dry-run", "./source"],
            Asking::AsIs,
            true,
        ),
        (
            "reading the install",
            &["plugin", "install", "./source"],
            Asking::AsIs,
            true,
        ),
        (
            "installing",
            &["plugin", "install", "./source"],
            Asking::Answering,
            true,
        ),
        (
            "installing it again",
            &["plugin", "install", "./source"],
            Asking::AsIs,
            false,
        ),
        (
            "rehearsing the update",
            &["plugin", "update", "--dry-run", "kavita", "./next"],
            Asking::AsIs,
            true,
        ),
        (
            "updating",
            &["plugin", "update", "kavita", "./next"],
            Asking::Answering,
            true,
        ),
        (
            "rehearsing the removal",
            &["plugin", "remove", "--dry-run", "kavita"],
            Asking::AsIs,
            true,
        ),
        (
            "removing",
            &["plugin", "remove", "kavita"],
            Asking::Answering,
            true,
        ),
        (
            "removing it again",
            &["plugin", "remove", "kavita"],
            Asking::AsIs,
            false,
        ),
    ];
    for (step, argv, asking, holds) in steps {
        let offer = match asking {
            Asking::AsIs => None,
            Asking::Answering => Some(offered(&root, argv)),
        };
        let asked: Vec<&str> = argv
            .iter()
            .copied()
            .chain(offer.iter().flat_map(|offer| ["--offer", offer.as_str()]))
            .collect();
        let (ended, said, wrong) = ran(&root, &asked);
        assert!(
            ended.is_some(),
            "{step} did not end with a status: {ended:?}"
        );
        assert_eq!(
            ended == Some(0),
            holds,
            "{step} ended with {ended:?}, where a script would branch the other way: {said}{wrong}"
        );
    }
}
