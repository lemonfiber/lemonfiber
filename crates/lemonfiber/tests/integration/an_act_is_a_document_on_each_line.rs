//! What a command that acts prints under `--json`: a document on each line of the output, the
//! rest on the error stream, and the code a person's run of it ends with.
//!
//! The container engine is a script that writes words of its own on both of its streams, as an
//! image pull does, so what reaches the output is a stream and not one report alone.

use std::os::unix::fs::PermissionsExt as _;

use lemonfiber_fixtures::scratch::Scratch;

use crate::a_reading_is_one_document::{LEFT, failed_to_start};
use crate::every_plugin_step_runs_unattended::{engine_agreeing, ran};

/// What the engine writes, which is no document.
const PULLING: &str = "sonarr Pulling \"layer\" 3/7";

/// A machine whose engine agrees to everything and says [`PULLING`] on both streams, and whose
/// last restart failed.
fn machine(named: &str) -> Scratch {
    let root = engine_agreeing(&format!("acting-{named}"));
    let docker = root.join("bin/docker");
    let said = format!("#!/bin/sh\necho '{PULLING}'\necho '{PULLING}' >&2\nexit 0\n");
    assert!(std::fs::write(&docker, said).is_ok());
    assert!(std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o755)).is_ok());
    let config = root.join("config").join("lemonfiber");
    assert!(std::fs::create_dir_all(&config).is_ok());
    failed_to_start(&config);
    root
}

/// The kind of the document on each line of `out`.
fn kinds(out: &str) -> Vec<String> {
    out.lines()
        .map(|line| {
            let read = serde_json::from_str::<serde_json::Value>(line).unwrap_or_default();
            let kind = read.pointer("/kind").and_then(serde_json::Value::as_str);
            assert!(kind.is_some(), "a line that is no document: {line}");
            kind.unwrap_or_default().to_owned()
        })
        .collect()
}

/// Each act prints documents alone, what the engine wrote and what the last restart left each
/// on a line of its own among them, and ends with the code it ends with for a person.
#[test]
fn an_act_prints_a_document_on_each_line_and_ends_with_the_same_code() {
    let acts: [(&str, &[&str], i32, &[&str]); 5] = [
        (
            "pulling",
            &["pull", "tv"],
            0,
            &["start", "start", "pull", "pull"],
        ),
        ("refused", &["pull", "no-such-form"], 1, &["start", "start"]),
        (
            "offered",
            &["config", "set", "DATA_ROOT", "/elsewhere"],
            0,
            &["start", "config"],
        ),
        (
            "elsewhere",
            &["config", "set", "LEMONFIBER_SUBTITLE_SETTLE_MINUTES", "30"],
            5,
            &["start"],
        ),
        (
            "setting",
            &["settings", "set", "LEMONFIBER_SUBTITLE_SETTLE_MINUTES=30"],
            0,
            &["start", "settings"],
        ),
    ];
    for (named, argv, ends, holds) in acts {
        let asked: Vec<&str> = std::iter::once("--json")
            .chain(argv.iter().copied())
            .collect();
        let (code, out, beside) = ran(&machine(named), &asked);
        let (person, said, _) = ran(&machine(&format!("{named}-plain")), argv);

        assert_eq!(
            (code, person),
            (Some(ends), Some(ends)),
            "{named}: {out}{beside}{said}"
        );
        assert_eq!(kinds(&out), holds, "{named}: {out}");
        assert!(out.contains(LEFT), "{named}: {out}");
        let refusal = serde_json::from_str::<serde_json::Value>(&beside);
        assert_eq!(refusal.is_ok(), ends != 0, "{named}: {beside}");
    }
}

/// A run with words for a person and no document puts them on the error stream under `--json`
/// and leaves the output empty.
#[test]
fn words_for_a_person_are_never_on_the_output_a_script_reads() {
    const WORDS: &str = "is already set up on this machine";
    let root = machine("words");
    let config = root.join("config").join("lemonfiber");
    assert!(std::fs::write(config.join(".env"), "DATA_ROOT=/srv/media\n").is_ok());

    let (code, out, beside) = ran(&root, &["--json"]);
    let (person, said, _) = ran(&root, &[]);

    assert!(said.contains(WORDS), "{said}");
    assert!(out.is_empty(), "{out}");
    assert!(beside.contains(WORDS), "{beside}");
    assert_eq!(code, person);
}
