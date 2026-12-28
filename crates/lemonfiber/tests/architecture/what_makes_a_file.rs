//! What may make a file or a directory: `lemonfiber_platform::fs` and its walk beneath a
//! directory, which give what root makes to whoever its directory belongs to.

use crate::source_tree::{production, sources, test_only};

/// What makes a file or a directory without saying whose it is.
const MAKING: [&str; 7] = [
    "fs::create_dir",
    "fs::write(",
    "fs::copy(",
    "File::create",
    "DirBuilder",
    ".create(true)",
    ".create_new(true)",
];

/// Each file that makes one of its own, and what it makes.
const APART: [(&str, &str); 5] = [
    (
        "lemonfiber-core/src/app/apply.rs",
        "the data location, given to the services by a rule of its own",
    ),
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
    MAKING
        .into_iter()
        .filter(|making| {
            text.lines()
                .map(str::trim_start)
                .any(|line| !line.starts_with("//") && line.contains(making))
        })
        .collect()
}

#[test]
fn nothing_makes_a_file_without_saying_whose_it_is() {
    let past: Vec<String> = sources()
        .iter()
        .filter(|(path, _)| !test_only(path))
        .map(|(path, text)| (path.to_string_lossy().replace('\\', "/"), text))
        .filter(|(path, _)| judged(path) && !APART.iter().any(|(apart, _)| path.ends_with(apart)))
        .flat_map(|(path, text)| {
            makes(production(text))
                .into_iter()
                .map(move |making| format!("{path}: {making}"))
        })
        .collect();

    assert!(
        past.is_empty(),
        "root would leave these its own in somebody else's directory; make them with \
         lemonfiber_platform::fs: {past:#?}"
    );
}

#[test]
fn each_file_set_apart_is_there_and_makes_something() {
    let sources = sources();
    for (apart, what) in APART {
        let found = sources
            .iter()
            .find(|(path, _)| path.to_string_lossy().replace('\\', "/").ends_with(apart));
        assert!(
            found.is_some_and(|(_, text)| !makes(production(text)).is_empty()),
            "{apart} makes nothing any more: {what}"
        );
    }
}

#[test]
fn a_file_made_past_the_platform_is_seen_and_one_only_spoken_of_is_not() {
    assert_eq!(makes("    std::fs::write(&at, text)?;"), ["fs::write("]);
    assert_eq!(makes("options.write(true).create(true)"), [".create(true)"]);
    assert!(makes("/// as `create_dir_all` and File::create do").is_empty());
}
