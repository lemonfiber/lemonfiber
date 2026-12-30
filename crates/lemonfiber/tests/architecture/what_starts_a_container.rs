//! What runs a container: every file that hands the engine a command asks the one check before a
//! start, or starts nothing.

use crate::source_tree::{production, sources, test_only};

/// What hands a command to the machine.
const RUNNING: [&str; 5] = [
    "runner.run(",
    "runner.run_with(",
    "runner.stream(",
    "registry::ran(",
    ".serve(serve)",
];

/// How a file asks the check before a start.
const ASKING: [&str; 3] = ["before(ctx", "before(self.ctx", "engine::before("];

/// Each file that hands the machine a command without asking, and why it starts no service of
/// the stack that was not running, or who asked before it.
const APART: [(&str, &str); 17] = [
    ("src/network.rs", "asks the machine's name"),
    ("src/machine.rs", "asks the machine what it is"),
    ("src/machine/sleeping.rs", "asks whether the machine sleeps"),
    ("src/app/replace.rs", "stops another program's containers"),
    ("src/app/plugins/owing.rs", "stops a plugin's services"),
    ("src/app/plugins/git.rs", "runs git"),
    (
        "src/app/plugins/proving.rs",
        "takes a plugin's containers away",
    ),
    (
        "src/app/plugins/proving/waiting.rs",
        "stops a plugin's services",
    ),
    ("src/app/project/sweeping.rs", "takes containers away"),
    ("src/app/watch/held.rs", "asks a container what it sees"),
    (
        "src/app/engine/declared.rs",
        "asks Compose what it declares",
    ),
    (
        "src/app/engine/first.rs",
        "stops what a first start could not claim",
    ),
    (
        "src/update/run/resting.rs",
        "starts again what the update asked before it stopped",
    ),
    ("src/uninstall/run/removing.rs", "takes the stack away"),
    (
        "src/doctor/bridging.rs",
        "asks the engine about its networks",
    ),
    (
        "src/doctor/autostart.rs",
        "asks whether Docker starts by itself",
    ),
    ("src/doctor/environment.rs", "asks Docker its version"),
];

/// A proof of a plugin's image, in a container of its own beside the stack.
const PROOFS: &str = "src/plugin/recording/served.rs";

#[test]
fn every_start_asks_the_one_check_before_it() {
    let past: Vec<String> = sources()
        .iter()
        .filter(|(path, _)| !test_only(path))
        .map(|(path, text)| (path.to_string_lossy().replace('\\', "/"), production(text)))
        .filter(|(path, _)| path.contains("crates/lemonfiber-core/src/") && !path.ends_with(PROOFS))
        .filter(|(path, _)| !APART.iter().any(|(apart, _)| path.ends_with(apart)))
        .filter(|(_, text)| RUNNING.iter().any(|running| text.contains(running)))
        .filter(|(_, text)| !ASKING.iter().any(|asking| text.contains(asking)))
        .map(|(path, _)| path)
        .collect();

    assert!(
        past.is_empty(),
        "these hand the engine a command without the check every start asks: {past:#?}"
    );
}

#[test]
fn each_file_set_apart_still_runs_something() {
    let sources = sources();
    for (apart, why) in APART.into_iter().chain([(PROOFS, "a proof")]) {
        let found = sources.iter().find(|(path, _)| {
            let path = path.to_string_lossy().replace('\\', "/");
            path.contains("crates/lemonfiber-core/") && path.ends_with(apart)
        });
        assert!(
            found.is_some_and(|(_, text)| RUNNING
                .iter()
                .any(|running| production(text).contains(running))),
            "{apart} runs nothing any more: {why}"
        );
    }
}
