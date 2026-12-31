//! That whatever lemonfiber writes among its own files is looked at, read from its source.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::LeftByRootCheck;
use crate::test_support::Holds as _;

/// Where the source that is part of the program is, from this crate.
const SOURCES: [&str; 3] = ["src", "../lemonfiber/src", "../lemonfiber-adapters/src"];

/// How the name of a file that is written among lemonfiber's own ends.
const ENDINGS: [&str; 5] = [".json", ".lock", ".log", ".yml", ".env"];

/// How a place directly beneath one of lemonfiber's two directories is written.
const BENEATH: [&str; 2] = ["config_dir().join(", "data_dir().join("];

/// Each file kept in a directory that is looked at whole, with that directory.
const WITHIN: [(&str, &str); 13] = [
    ("backfill-asked.json", "playback"),
    ("hidden.json", "playback"),
    ("recorder.json", "playback"),
    ("proved.json", "playback"),
    ("proved.json", "metrics"),
    ("proved.json", "cleanup"),
    ("plans.json", "cleanup"),
    ("emitted.json", "metrics"),
    ("failed.json", "metrics"),
    ("scraper.lock", "metrics"),
    ("dashboards.json", "metrics-dashboards"),
    ("reading.json", "copying"),
    ("reading.lock", "copying"),
];

/// Each name that is no file of lemonfiber's own on this machine, with what it is.
const APART: [(&str, &str); 10] = [
    ("beside.yml", "only ever taken away"),
    ("compose.yml", "only ever taken away"),
    ("config.json", "Docker's own"),
    ("meta.json", "Docker's own"),
    ("manifest.json", "in a backup archive"),
    ("configuration.env", "in a support bundle"),
    (
        "served.json",
        "beside the certificate, in the directory pairing rests on",
    ),
    ("systemd/user", "where a login starts what is kept running"),
    (
        "lemonfiber/tasks",
        "where a login starts what is kept running",
    ),
    ("media", "the household's own library"),
];

/// Every source file beneath `at` that is no test.
fn sources(at: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let path = entry.path();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        if stem.contains("test") || stem == "fixtures" {
            continue;
        }
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|one| one == "rs") {
            into.push(path);
        }
    }
}

/// What each constant of `code` that is one string is called and holds.
fn constants(code: &str) -> impl Iterator<Item = (&str, &str)> {
    code.lines().filter_map(|line| {
        let (_, rest) = line.split_once("const ")?;
        let (name, rest) = rest.split_once(": &str = \"")?;
        Some((name, rest.split_once('"')?.0))
    })
}

/// Every name in `code` a file could be written under: each string that ends as one does, and
/// each that is joined to a directory of lemonfiber's, by its constant in `known` where it has one.
fn named<'a>(code: &'a str, known: &BTreeMap<&str, &'a str>) -> Vec<&'a str> {
    let whole = code
        .split('"')
        .filter(|one| ENDINGS.iter().any(|ending| one.ends_with(ending)))
        .filter(|one| {
            !one.contains(|letter: char| letter.is_whitespace() || "/{".contains(letter))
        });
    let joined = BENEATH
        .iter()
        .flat_map(|beneath| code.split(beneath).skip(1))
        .filter_map(|after| after.split([')', ',']).next())
        .filter_map(|given| match given.strip_prefix('"') {
            Some(text) => text.strip_suffix('"'),
            None => known.get(given.rsplit("::").next()?).copied(),
        });
    whole.chain(joined).collect()
}

/// Every name lemonfiber's source writes a file or a directory of its own under is one this check
/// looks at, stands in a directory it looks at whole, or is named here with what it is instead.
#[test]
fn every_name_lemonfiber_writes_its_own_files_under_is_looked_at() {
    let env = crate::test_support::env_without_password("left-by-root-listed");
    let mut ctx = crate::test_support::a_context().build();
    ctx.settings.stack_dir = Some(env.with_file_name("stack"));
    ctx.settings.env_file = Some(env.to_path_buf());
    let ctx = ctx.holding(env);
    let check = LeftByRootCheck::of(&ctx);
    let own: BTreeSet<String> = check
        .own
        .iter()
        .filter_map(|at| at.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    let mut files = Vec::new();
    for from in SOURCES {
        sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join(from),
            &mut files,
        );
    }
    let read: Vec<String> = files
        .iter()
        .filter_map(|at| std::fs::read_to_string(at).ok())
        .map(|text| {
            let code = text.lines().filter(|line| !line.trim().starts_with("//"));
            code.collect::<Vec<_>>().join("\n")
        })
        .collect();
    let known: BTreeMap<&str, &str> = read.iter().flat_map(|code| constants(code)).collect();
    let names: BTreeSet<&str> = read.iter().flat_map(|code| named(code, &known)).collect();

    let whole = |name: &str| {
        let mut within = WITHIN.iter().filter(|(one, _)| *one == name).peekable();
        within.peek().is_some() && within.all(|(_, directory)| own.contains(*directory))
    };
    let unlooked: Vec<&&str> = names
        .iter()
        .filter(|name| !(name.starts_with('.') && **name != ".env"))
        .filter(|name| !own.contains(**name) && !whole(name))
        .filter(|name| APART.iter().all(|(one, _)| one != *name))
        .collect();

    assert!(names.len() > 70, "only {} names were read", names.len());
    for one in ["lifecycle.lock", "stack-listener.acting.lock", "checkouts"] {
        assert!(names.contains(one) && own.contains(one), "{one}");
    }
    assert!(
        unlooked.is_empty(),
        "lemonfiber writes these and the check for root's files looks at none of them: {unlooked:?}"
    );
}
