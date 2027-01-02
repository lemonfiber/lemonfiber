//! What a command that only answers prints under `--json`: its answer, and nothing beside it.
//!
//! Every read the web API serves and every sampled command that only answers is carried out on a
//! machine whose last restart failed, which is said at the next command whatever that is.

use std::path::Path;
use std::sync::Arc;

use lemonfiber_api::read::table::{self, Wanted};
use lemonfiber_core::app::{Command, Diagnosing, dispatch, rehearsal};
use lemonfiber_core::condition::{Conditions, Fault};
use lemonfiber_core::doctor::Narrowing;
use lemonfiber_core::error::Severity;
use lemonfiber_core::instant::Instant;
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::scratch::Scratch;

use crate::a_rehearsal_changes_nothing::{beyond_the_command_line, rehearsing, samples, scratch};

/// The binary Cargo built for this test.
const BINARY: &str = env!("CARGO_BIN_EXE_lemonfiber");

/// What the last restart left, as the next command says it.
pub(crate) const LEFT: &str = "the stack would not start";

/// Write down beside the settings in `dir` that the last restart failed.
pub(crate) fn failed_to_start(dir: &Path) {
    let mut conditions = Conditions::default();
    conditions.observe(
        "boot.start",
        Some(&Fault::new(
            "boot.failed",
            Severity::Warning,
            LEFT,
            "nothing has been running since",
            "Run lemonfiber up",
        )),
        Instant::from_seconds(1_000),
    );
    let written = serde_json::to_string(&conditions).unwrap_or_default();
    assert!(std::fs::write(dir.join("conditions.json"), written).is_ok());
}

/// The parameters `read` is refused without.
fn needed(read: &str) -> Option<&'static str> {
    match read {
        table::TITLE
        | table::WATCHING
        | table::CHANNELS
        | table::GUIDE
        | table::HELD
        | table::WATCHED => Some("member=ada"),
        table::TRACE => Some("term=dune"),
        table::UPDATE => Some("what=stack"),
        _ => None,
    }
}

/// Every command that only answers: each the web API reads, each sampled one, and a diagnosis
/// somebody asked for at a terminal.
fn answering() -> Vec<(String, Command)> {
    let read = table::OFFERED.iter().map(|read| {
        let command = table::wanted(read, needed(read))
            .ok()
            .map(|given| Wanted {
                title: Some("1".to_owned()),
                dashboard: Some("stack".to_owned()),
                ..given
            })
            .and_then(|given| table::named(read, given).ok());
        assert!(command.is_some(), "{read} names no command");
        ((*read).to_owned(), command)
    });
    let mut all: Vec<(String, Command)> = read
        .filter_map(|(read, command)| Some((read, command?)))
        .collect();
    for (read, command) in &all {
        assert!(command.only_answers(), "{read} is read and is no answer");
    }
    let sampled = samples().into_iter().chain(beyond_the_command_line());
    all.extend(
        sampled
            .filter(|(_, command)| command.only_answers())
            .map(|(named, command)| (named.to_owned(), command)),
    );
    all.push((
        "doctor".to_owned(),
        Command::Doctor(Diagnosing {
            narrowing: Narrowing::Suite,
            disruptive: false,
            by_hand: true,
            accept: None,
        }),
    ));
    all
}

#[tokio::test]
async fn a_command_that_only_answers_says_nothing_beside_its_one_document() {
    let mut wrong = Vec::new();
    for (place, (named, command)) in answering().into_iter().enumerate() {
        let dir = scratch(&format!("one-document-{place}"), true);
        failed_to_start(&dir);
        let settles = !rehearsal::unsettled(&command);
        let (mut ctx, _) = rehearsing(&dir);
        ctx.dry_run = false;
        let (narrated, aside) = (Arc::new(Heard::default()), Arc::new(Heard::default()));
        let ctx = ctx
            .with_narrator(narrated.clone())
            .with_aside(aside.clone());

        let _ = dispatch(command, &ctx).await;

        let beside = aside.said().iter().any(|line| line.contains(LEFT));
        if !narrated.said().is_empty() || beside != settles {
            wrong.push(format!(
                "{named}: {:?}, {:?}",
                narrated.said(),
                aside.said()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The binary asked `asked` on the machine in `home`: its output, its error stream and the code
/// it ended with.
fn ran(home: &Path, asked: &[&str]) -> (String, String, Option<i32>) {
    let ran = std::process::Command::new(BINARY)
        .arg("--config-dir")
        .arg(home.join("config"))
        .arg("--data-dir")
        .arg(home.join("data"))
        .args(asked)
        .env_clear()
        .env("PATH", "")
        .env("HOME", home)
        .current_dir(home)
        .output();
    ran.map(|ran| {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (text(&ran.stdout), text(&ran.stderr), ran.status.code())
    })
    .unwrap_or_default()
}

/// A script reads one document on the output, what the last restart left on the error stream and
/// the same code a person's run ends with, and finds what the restart left in the `boot` document.
#[test]
fn the_binary_prints_one_document_and_the_rest_beside_it() {
    for asked in ["version", "forms", "boot", "history", "doctor"] {
        let home = Scratch::new(&format!("one-document-{asked}"));
        let config = home.join("config").join("lemonfiber");
        for dir in [&config, &home.join("data")] {
            assert!(std::fs::create_dir_all(dir).is_ok());
        }
        failed_to_start(&config);

        let (out, beside, code) = ran(home.path(), &["--json", asked]);

        let document = serde_json::from_str::<serde_json::Value>(&out);
        assert!(document.is_ok(), "{asked}: {out}");
        assert!(beside.contains(LEFT), "{asked}: {beside}");
        assert_eq!(code, ran(home.path(), &[asked]).2, "{asked}");
        if asked == "boot" {
            let failing = document.is_ok_and(|said| said.pointer("/data/failing_since").is_some());
            assert!(failing, "{out}");
        }
    }
}
