//! What is taken from Lunarlight: every component at one full commit, in each lockfile, and
//! no dependency back that only the code it replaced here used.

use std::path::Path;

use crate::source_tree::workspace_root;

/// Where Lunarlight is taken from, as a lockfile writes it.
const LUNARLIGHT: &str = "git+https://github.com/nightworksio/lunarlight";

/// A commit, and another, for the cases beneath.
const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER_COMMIT: &str = "89abcdef0123456789abcdef0123456789abcdef";

/// Each dependency that went with the code a component of Lunarlight replaced.
const GONE: [&str; 3] = ["argon2", "percent-encoding", "promql-parser"];

/// Whether `said` is a full commit.
fn is_commit(said: &str) -> bool {
    said.len() == 40
        && said
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The one commit the lockfile `lock` takes Lunarlight at, where it takes any of it, or what
/// is wrong with how it does.
fn pinned(lock: &str) -> Result<Option<&str>, String> {
    let mut commit = None;
    for source in lock
        .lines()
        .filter_map(|line| line.strip_prefix("source = \"")?.strip_suffix('"'))
        .filter(|source| source.starts_with(LUNARLIGHT))
    {
        let (asked, resolved) = source.split_once('#').unwrap_or((source, ""));
        let rev = asked.split_once("?rev=").map_or("", |(_, rev)| rev);
        if !is_commit(rev) || rev != resolved {
            return Err(format!("{source} names no full commit by `rev`"));
        }
        if commit.is_some_and(|held| held != rev) {
            return Err(format!("{source} is a second commit beside {commit:?}"));
        }
        commit = Some(rev);
    }
    Ok(commit)
}

/// The dependencies of [`GONE`] the manifest `manifest` declares, in any of its tables.
fn declared(manifest: &str) -> Vec<&'static str> {
    GONE.into_iter()
        .filter(|gone| {
            manifest.lines().any(|line| {
                line.split(['=', '.', ' ']).next() == Some(gone)
                    || line.trim_end_matches(']').ends_with(&format!(".{gone}"))
            })
        })
        .collect()
}

/// The text of the file at `at` in the workspace.
fn read(at: &Path) -> String {
    let text = std::fs::read_to_string(at);
    assert!(text.is_ok(), "{}: {text:?}", at.display());
    text.unwrap_or_default()
}

#[test]
fn a_lockfile_taking_lunarlight_at_anything_but_one_full_commit_is_refused() {
    let taken = |sources: &[String]| {
        let packages: Vec<String> = sources
            .iter()
            .map(|source| format!("[[package]]\nsource = \"{source}\"\n"))
            .collect();
        let lock = packages.concat();
        pinned(&lock).map(|commit| commit.map(str::to_owned))
    };
    let at = |rev: &str, resolved: &str| format!("{LUNARLIGHT}?rev={rev}#{resolved}");
    let one = at(COMMIT, COMMIT);

    assert_eq!(
        taken(&[one.clone(), one.clone()]),
        Ok(Some(COMMIT.to_owned()))
    );
    for refused in [
        format!("{LUNARLIGHT}?branch=main#{COMMIT}"),
        format!("{LUNARLIGHT}?tag=v0.1.0#{COMMIT}"),
        format!("{LUNARLIGHT}#{COMMIT}"),
        at("0123456", COMMIT),
        at(COMMIT, OTHER_COMMIT),
    ] {
        assert!(taken(std::slice::from_ref(&refused)).is_err(), "{refused}");
    }
    assert!(taken(&[one, at(OTHER_COMMIT, OTHER_COMMIT)]).is_err());
}

#[test]
fn every_lockfile_takes_lunarlight_at_the_one_commit_the_workspace_names() {
    let root = workspace_root();
    let commits = ["Cargo.lock", "fuzz/Cargo.lock"].map(|lock| {
        let lock = read(&root.join(lock));
        pinned(&lock).map(|commit| commit.map(str::to_owned))
    });
    let [Ok(Some(ours)), fuzzed] = &commits else {
        unreachable!("the workspace takes Lunarlight at one commit: {commits:?}");
    };
    assert_eq!(fuzzed, &Ok(Some(ours.clone())));
    assert!(read(&root.join("Cargo.toml")).contains(&format!("rev = \"{ours}\"")));
}

#[test]
fn no_dependency_of_the_code_lunarlight_replaced_comes_back() {
    assert_eq!(declared("argon2 = { version = \"0.6\" }"), ["argon2"]);
    assert_eq!(declared("[dependencies.promql-parser]"), ["promql-parser"]);
    assert_eq!(declared("percent-encoding.workspace = true").len(), 1);
    assert!(declared("serde = \"1\"\n# argon2 is Lunarlight's").is_empty());

    let root = workspace_root();
    let crates = std::fs::read_dir(root.join("crates"));
    let mut manifests: Vec<_> = crates
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.path().join("Cargo.toml"))
        .collect();
    assert!(manifests.len() > 10, "{manifests:?}");
    manifests.extend([root.join("Cargo.toml"), root.join("fuzz/Cargo.toml")]);
    for manifest in manifests {
        let back = declared(&read(&manifest));
        assert!(back.is_empty(), "{} declares {back:?}", manifest.display());
    }
}
