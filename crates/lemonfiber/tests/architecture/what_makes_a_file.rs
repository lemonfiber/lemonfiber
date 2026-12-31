//! What may make a file or a directory, open one to write, move it or take it away:
//! `lemonfiber_platform::fs` and its walk beneath a directory, which go through no link and give
//! what root makes to whoever its directory belongs to; and what may read a file or list a
//! directory, which goes the same way, since root is led to a file to read as it is to one to
//! write.

use std::collections::BTreeSet;

use crate::source_tree::{crates_that_ship, production, sources, test_only};

/// What makes, opens to write, links, moves, changes the mode of or takes away a file or a
/// directory by its path alone.
const MAKING: [&str; 26] = [
    "fs::create_dir",
    "fs::create_dir_all",
    "fs::write",
    "fs::copy",
    "fs::rename",
    "fs::hard_link",
    "fs::soft_link",
    "fs::symlink",
    "fs::symlink_file",
    "fs::symlink_dir",
    "fs::set_permissions",
    "fs::set_mode_at",
    "File::create",
    "File::create_new",
    "DirBuilder",
    "OpenOptions",
    ".create(true)",
    ".create_new(true)",
    ".write(true)",
    ".append(true)",
    "std::fs::remove_file",
    "std::fs::remove_dir",
    "std::fs::remove_dir_all",
    "tokio::fs::remove_file",
    "tokio::fs::remove_dir",
    "tokio::fs::remove_dir_all",
];

/// What reads a file or lists a directory by its path alone.
const READING: [&str; 5] = [
    "fs::read",
    "fs::read_to_string",
    "fs::read_dir",
    "File::open",
    ".read(true)",
];

/// A file set apart, what it does past the platform's own calls, and why nobody else leads root
/// there.
type Apart = (&'static str, &'static [&'static str], &'static str);

/// Each file set apart.
const APART: [Apart; 11] = [
    (
        "lemonfiber/src/context.rs",
        &["fs::read_to_string"],
        "the kernel's own table of mounts, at one path that is written here",
    ),
    (
        "lemonfiber/src/translate.rs",
        &["fs::read_to_string"],
        "the one file whoever runs it names at their own terminal, a pipe among them",
    ),
    (
        "lemonfiber/src/translate/extending.rs",
        &["fs::read_to_string"],
        "each key whoever runs it names at their own terminal, a pipe among them",
    ),
    (
        "lemonfiber/src/reference.rs",
        &[
            "fs::create_dir_all",
            "fs::write",
            "std::fs::remove_file",
            "fs::read_dir",
        ],
        "the reference pages, written into the repository by an example and by no command",
    ),
    (
        "lemonfiber-core/src/plugin/program/throwaway.rs",
        &[
            "fs::create_dir",
            "fs::write",
            "fs::set_mode_at",
            ".create_new(true)",
            ".write(true)",
            "std::fs::remove_file",
            "std::fs::remove_dir_all",
            "fs::read_dir",
        ],
        "a copy in a directory it makes new and closes to everybody else, in one that for root is \
         root's own",
    ),
    (
        "lemonfiber-adapters/src/filesystem.rs",
        &["fs::hard_link"],
        "a second name of the file a check of the volume just made, beside it",
    ),
    (
        "lemonfiber-adapters/src/hosting/task_scheduler.rs",
        &["fs::write"],
        "a definition for a scheduler of Windows, where no user is root",
    ),
    (
        "lemonfiber-adapters/src/docker/context.rs",
        &["fs::read_to_string", "fs::read_dir"],
        "the name and the address of an engine in Docker's own configuration, which Docker reads \
         the same way; nothing else of it is kept or shown",
    ),
    (
        "lemonfiber-adapters/src/occupancy.rs",
        &["fs::read_dir"],
        "names and sizes in the media library, no link followed and no file opened",
    ),
    (
        "lemonfiber-api/src/contract/layout.rs",
        &[
            "fs::create_dir_all",
            "fs::write",
            "fs::rename",
            "std::fs::remove_dir_all",
            "fs::read_to_string",
            "fs::read_dir",
        ],
        "the contract's files, written into the repository by an example and by no command",
    ),
    (
        "lemonfiber-api/src/contract/released.rs",
        &["fs::read_to_string"],
        "the contract a release carried, read in the repository by an example and by no command",
    ),
];

/// The crate every other one makes and reads files through.
const PLATFORM: &str = "lemonfiber-platform";

/// Whether the file at `path` is in a crate the binary is built from, and not the platform's own.
fn judged(path: &str, ships: &BTreeSet<String>) -> bool {
    path.rsplit_once("crates/")
        .and_then(|(_, beneath)| beneath.split_once("/src/"))
        .is_some_and(|(named, _)| named != PLATFORM && ships.contains(named))
}

/// Every place in `text` that makes a file or a directory past the platform's own calls.
fn makes(text: &str) -> Vec<&'static str> {
    holds(text, &MAKING)
}

/// Every place in `text` that reads a file or lists a directory past the platform's own calls.
fn reads(text: &str) -> Vec<&'static str> {
    holds(text, &READING)
}

/// Each of `calls` that a line of `text` which is no comment names, whether it calls it there or
/// hands it on.
fn holds(text: &str, calls: &[&'static str]) -> Vec<&'static str> {
    let named = |line: &str, call: &str| {
        line.match_indices(call).any(|(at, _)| {
            let after = line.get(at + call.len()..).unwrap_or_default();
            call.ends_with(')')
                || !after.starts_with(|next: char| next.is_alphanumeric() || next == '_')
        })
    };
    calls
        .iter()
        .copied()
        .filter(|call| {
            text.lines()
                .map(str::trim_start)
                .any(|line| !line.starts_with("//") && named(line, call))
        })
        .collect()
}

/// Whether `text` takes in the standard library's or tokio's file calls under a shorter name, by
/// which no line of it could be told from one that calls the platform's.
fn shortens(text: &str) -> bool {
    let lower = |name: &str| name.starts_with(|first: char| first.is_ascii_lowercase());
    text.split(';')
        .filter_map(|part| part.rsplit_once("use ").map(|(_, import)| import))
        .filter(|import| import.starts_with("std::") || import.starts_with("tokio::"))
        .any(|import| {
            let module = import
                .split(['{', '}', ',', ' ', '\n'])
                .any(|part| ["fs", "std::fs", "tokio::fs"].contains(&part));
            let calls = import.split("fs::").skip(1).any(|named| {
                let names = named.strip_prefix('{').map_or_else(
                    || named.split(['}', ',', ' ', '\n']).take(1).collect(),
                    |group| {
                        let group = group.split('}').next().unwrap_or(group);
                        group.split(',').map(str::trim).collect::<Vec<_>>()
                    },
                );
                names.iter().any(|name| *name == "*" || lower(name))
            });
            module || calls
        })
}

/// Every call `found` finds in a file that is shipped and is not set apart for it.
fn past(found: fn(&str) -> Vec<&'static str>) -> Vec<String> {
    let ships = crates_that_ship();
    sources()
        .iter()
        .filter(|(path, _)| !test_only(path))
        .map(|(path, text)| (path.to_string_lossy().replace('\\', "/"), text))
        .filter(|(path, _)| judged(path, &ships))
        .flat_map(|(path, text)| {
            let apart = APART
                .iter()
                .find(|(apart, ..)| path.ends_with(apart))
                .map_or(&[][..], |(_, calls, _)| calls);
            found(production(text))
                .into_iter()
                .filter(|call| !apart.contains(call))
                .map(move |call| format!("{path}: {call}"))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn nothing_makes_a_file_without_saying_whose_it_is() {
    let past = past(makes);

    assert!(
        past.is_empty(),
        "root would leave these its own in somebody else's directory; make them with \
         lemonfiber_platform::fs: {past:#?}"
    );
}

#[test]
fn nothing_reads_a_file_by_its_path_alone() {
    let past = past(reads);

    assert!(
        past.is_empty(),
        "root would read these through whatever link somebody else put there; read them with \
         lemonfiber_platform::fs: {past:#?}"
    );
}

#[test]
fn nothing_takes_the_file_calls_in_under_a_shorter_name() {
    let ships = crates_that_ship();
    let shortened: Vec<String> = sources()
        .iter()
        .filter(|(path, _)| !test_only(path))
        .map(|(path, text)| (path.to_string_lossy().replace('\\', "/"), text))
        .filter(|(path, text)| judged(path, &ships) && shortens(production(text)))
        .map(|(path, _)| path)
        .collect();

    assert!(
        shortened.is_empty(),
        "these name the calls so that nothing here sees them; write each out from std::fs: \
         {shortened:#?}"
    );
}

#[test]
fn every_crate_the_binary_is_built_from_is_judged() {
    let ships = crates_that_ship();
    for named in [
        "lemonfiber",
        "lemonfiber-core",
        "lemonfiber-manifest",
        "lemonfiber-plugin",
    ] {
        assert!(
            judged(&format!("/a/crates/{named}/src/lib.rs"), &ships),
            "{named}"
        );
    }
    assert!(!judged("/a/crates/lemonfiber-platform/src/fs.rs", &ships));
    assert!(!judged("/a/crates/lemonfiber-testing/src/lib.rs", &ships));
}

#[test]
fn each_file_set_apart_does_what_it_is_set_apart_for_and_nothing_else() {
    let sources = sources();
    for (apart, calls, what) in APART {
        let stands = sources
            .iter()
            .find(|(path, _)| path.to_string_lossy().replace('\\', "/").ends_with(apart));
        let does: BTreeSet<&str> = stands
            .map(|(_, text)| production(text))
            .into_iter()
            .flat_map(|text| [makes(text), reads(text)].concat())
            .collect();
        let said: BTreeSet<&str> = calls.iter().copied().collect();
        assert_eq!(does, said, "{apart}: {what}");
    }
}

#[test]
fn a_file_made_past_the_platform_is_seen_and_one_only_spoken_of_is_not() {
    assert_eq!(makes("    std::fs::write(&at, text)?;"), ["fs::write"]);
    assert_eq!(
        makes("options.write(true).create(true)"),
        [".create(true)", ".write(true)"]
    );
    assert_eq!(
        makes("std::fs::File::options().append(true).open(at)"),
        [".append(true)"]
    );
    assert_eq!(
        makes("std::fs::remove_dir_all(at)"),
        ["std::fs::remove_dir_all"]
    );
    assert_eq!(
        makes("paths.map(std::fs::remove_file)"),
        ["std::fs::remove_file"]
    );
    assert_eq!(makes("tokio::fs::hard_link(from, to)"), ["fs::hard_link"]);
    assert_eq!(makes("fs::set_mode_at(at, mode)"), ["fs::set_mode_at"]);
    assert_eq!(makes("std::os::unix::fs::symlink(a, b)"), ["fs::symlink"]);
    for ours in [
        "remove_file(at)",
        "write_shared(at, text)",
        "renamed(from, to)",
    ] {
        assert!(
            makes(&format!("lemonfiber_platform::fs::{ours}")).is_empty(),
            "{ours}"
        );
    }
    assert!(makes("std::fs::symlink_metadata(at)").is_empty());
    assert!(makes("/// as `create_dir_all` and File::create do").is_empty());
}

#[test]
fn a_file_read_past_the_platform_is_seen_and_one_read_through_it_is_not() {
    assert_eq!(
        reads("    match std::fs::read_to_string(&path) {"),
        ["fs::read_to_string"]
    );
    assert_eq!(
        reads("beside_env(ctx, KEPT).map(std::fs::read_to_string);"),
        ["fs::read_to_string"]
    );
    assert_eq!(reads("tokio::fs::read(at).await"), ["fs::read"]);
    assert_eq!(
        reads("File::open(at).and_then(|_| std::fs::read_dir(at))"),
        ["fs::read_dir", "File::open"]
    );
    assert!(reads("lemonfiber_platform::fs::text(path)").is_empty());
    assert!(reads("lemonfiber_platform::fs::reading(path)").is_empty());
    assert!(reads("/// as `std::fs::read(` does").is_empty());
}

#[test]
fn a_shorter_name_for_the_file_calls_is_seen_and_a_type_of_theirs_is_not() {
    for short in [
        "use std::fs;",
        "use std::{fs, io};",
        "use std::fs::{self, File};",
        "use std::fs::{File, read_to_string};",
        "use std::fs as files;",
        "use tokio::fs::*;",
        "use std::{\n    fs::write,\n    io,\n};",
    ] {
        assert!(shortens(short), "{short}");
    }
    for long in [
        "use std::fs::File;",
        "use std::fs::{File, Metadata};",
        "use std::{fs::File, io};",
        "use lemonfiber_platform::fs;",
        "use std::path::Path;",
    ] {
        assert!(!shortens(long), "{long}");
    }
}
