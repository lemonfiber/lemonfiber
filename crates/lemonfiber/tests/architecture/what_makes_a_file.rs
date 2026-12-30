//! What may make a file or a directory, open one to write, move it or take it away:
//! `lemonfiber_platform::fs` and its walk beneath a directory, which go through no link and give
//! what root makes to whoever its directory belongs to; and what may read a file or list a
//! directory, which goes the same way, since root is led to a file to read as it is to one to
//! write.

use crate::source_tree::{production, sources, test_only};

/// What makes, opens to write, moves or takes away a file or a directory by its path alone.
const MAKING: [&str; 13] = [
    "fs::create_dir",
    "fs::write(",
    "fs::copy(",
    "File::create",
    "DirBuilder",
    ".create(true)",
    ".create_new(true)",
    ".write(true)",
    ".append(true)",
    "fs::rename(",
    "std::fs::remove_",
    "tokio::fs::remove_",
    "tokio::fs::File::create",
];

/// What reads a file or lists a directory by its path alone.
const READING: [&str; 5] = [
    "fs::read(",
    "fs::read_to_string(",
    "fs::read_dir(",
    "File::open(",
    ".read(true)",
];

/// Each file that reads one past the platform's own calls, and what it reads.
const READ_APART: [(&str, &str); 9] = [
    (
        "lemonfiber/src/context.rs",
        "the machine's own table of mounts",
    ),
    (
        "lemonfiber/src/translate.rs",
        "a file whoever runs it names at their own terminal, a pipe among them",
    ),
    (
        "lemonfiber/src/translate/extending.rs",
        "a key whoever runs it names at their own terminal, a pipe among them",
    ),
    (
        "lemonfiber/src/reference.rs",
        "the reference pages, in the repository",
    ),
    (
        "lemonfiber-core/src/plugin/program/throwaway.rs",
        "the names in the machine's temporary directory",
    ),
    (
        "lemonfiber-adapters/src/docker/context.rs",
        "Docker's own configuration, which Docker reads the same way",
    ),
    (
        "lemonfiber-adapters/src/occupancy.rs",
        "how many bytes the media library holds, and nothing of what is in it",
    ),
    (
        "lemonfiber-api/src/contract/layout.rs",
        "the contract's files, in the repository",
    ),
    (
        "lemonfiber-api/src/contract/released.rs",
        "the contract a release carried, in the repository",
    ),
];

/// Each file that makes one of its own, and what it makes.
const APART: [(&str, &str); 4] = [
    (
        "lemonfiber-core/src/plugin/program/throwaway.rs",
        "a copy in the machine's temporary directory, taken away after one run",
    ),
    (
        "lemonfiber-adapters/src/hosting/task_scheduler.rs",
        "a definition for a scheduler of Windows, where no user is root",
    ),
    (
        "lemonfiber/src/reference.rs",
        "the reference pages, in the repository",
    ),
    (
        "lemonfiber-api/src/contract/layout.rs",
        "the contract's files, in the repository",
    ),
];

/// Whether the file at `path` is one lemonfiber ships and not the platform's own.
fn judged(path: &str) -> bool {
    [
        "lemonfiber/",
        "lemonfiber-core/",
        "lemonfiber-adapters/",
        "lemonfiber-api/",
    ]
    .iter()
    .any(|part| path.contains(&format!("crates/{part}src/")))
}

/// Every place in `text` that makes a file or a directory past the platform's own calls.
fn makes(text: &str) -> Vec<&'static str> {
    holds(text, &MAKING)
}

/// Every place in `text` that reads a file or lists a directory past the platform's own calls.
fn reads(text: &str) -> Vec<&'static str> {
    holds(text, &READING)
}

/// Each of `calls` that a line of `text` which is no comment holds.
fn holds(text: &str, calls: &[&'static str]) -> Vec<&'static str> {
    calls
        .iter()
        .copied()
        .filter(|call| {
            text.lines()
                .map(str::trim_start)
                .any(|line| !line.starts_with("//") && line.contains(call))
        })
        .collect()
}

/// Every call `found` finds in a file that is shipped and none of `apart`.
fn past(found: fn(&str) -> Vec<&'static str>, apart: &[(&str, &str)]) -> Vec<String> {
    sources()
        .iter()
        .filter(|(path, _)| !test_only(path))
        .map(|(path, text)| (path.to_string_lossy().replace('\\', "/"), text))
        .filter(|(path, _)| judged(path) && !apart.iter().any(|(apart, _)| path.ends_with(apart)))
        .flat_map(|(path, text)| {
            found(production(text))
                .into_iter()
                .map(move |call| format!("{path}: {call}"))
        })
        .collect()
}

#[test]
fn nothing_makes_a_file_without_saying_whose_it_is() {
    let past = past(makes, &APART);

    assert!(
        past.is_empty(),
        "root would leave these its own in somebody else's directory; make them with \
         lemonfiber_platform::fs: {past:#?}"
    );
}

#[test]
fn nothing_reads_a_file_by_its_path_alone() {
    let past = past(reads, &READ_APART);

    assert!(
        past.is_empty(),
        "root would read these through whatever link somebody else put there; read them with \
         lemonfiber_platform::fs: {past:#?}"
    );
}

#[test]
fn each_file_set_apart_is_there_and_does_what_it_is_set_apart_for() {
    let sources = sources();
    let made = APART.map(|one| (one, makes as fn(&str) -> Vec<&'static str>));
    let read = READ_APART.map(|one| (one, reads as fn(&str) -> Vec<&'static str>));
    for ((apart, what), found) in made.into_iter().chain(read) {
        let stands = sources
            .iter()
            .find(|(path, _)| path.to_string_lossy().replace('\\', "/").ends_with(apart));
        assert!(
            stands.is_some_and(|(_, text)| !found(production(text)).is_empty()),
            "{apart} does it no more: {what}"
        );
    }
}

#[test]
fn a_file_made_past_the_platform_is_seen_and_one_only_spoken_of_is_not() {
    assert_eq!(makes("    std::fs::write(&at, text)?;"), ["fs::write("]);
    assert_eq!(
        makes("options.write(true).create(true)"),
        [".create(true)", ".write(true)"]
    );
    assert_eq!(
        makes("std::fs::File::options().append(true).open(at)"),
        [".append(true)"]
    );
    assert_eq!(makes("std::fs::remove_file(at)"), ["std::fs::remove_"]);
    assert!(makes("lemonfiber_platform::fs::remove_file(at)").is_empty());
    assert!(makes("/// as `create_dir_all` and File::create do").is_empty());
}

#[test]
fn a_file_read_past_the_platform_is_seen_and_one_read_through_it_is_not() {
    assert_eq!(
        reads("    match std::fs::read_to_string(&path) {"),
        ["fs::read_to_string("]
    );
    assert_eq!(reads("tokio::fs::read(at).await"), ["fs::read("]);
    assert_eq!(
        reads("File::open(at).and_then(|_| std::fs::read_dir(at))"),
        ["fs::read_dir(", "File::open("]
    );
    assert!(reads("lemonfiber_platform::fs::text(path)").is_empty());
    assert!(reads("/// as `std::fs::read(` does").is_empty());
}
