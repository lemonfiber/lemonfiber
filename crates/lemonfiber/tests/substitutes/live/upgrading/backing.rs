//! A backup of the stack the release set up, taken as the first thing this build does with it,
//! and what its restore brings back.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::super::core::{Core, Ran};
use super::super::step;
use super::{documents, left_out, running, UP};

/// Whose the file is that no user of this stack may read.
const FOREIGN: &str = "911:1911";

/// Run `args` as root, since a service's files are its own, and answer what it printed.
fn as_root(args: &[&str]) -> Option<String> {
    let ran = Command::new("sudo").arg("-n").args(args).output().ok()?;
    let said = String::from_utf8_lossy(&ran.stdout).trim().to_owned();
    ran.status.success().then_some(said)
}

/// Whose the file at `path` is, with what mode, how large and with what in it.
fn stood(path: &Path) -> Option<(String, String)> {
    let at = path.display().to_string();
    let is = as_root(&["stat", "-c", "%u:%g %a %s", &at])?;
    let holds = as_root(&["sha256sum", &at])?;
    Some((is, holds))
}

/// Where the backup `ran` made is.
fn filed(ran: &Ran) -> String {
    documents(ran)
        .find_map(|one| one.pointer("/data/path").and_then(Value::as_str))
        .unwrap_or_default()
        .to_owned()
}

/// Take each of `files` away, restore the backup at `path`, and hold each to being what it was.
fn brought_back(core: &Core, path: &str, files: &[PathBuf], what: &str) {
    let before: Vec<_> = files.iter().map(|file| stood(file)).collect();
    println!("{what}, before: {before:?}");
    assert!(before.iter().all(Option::is_some), "{what}: {files:?}");
    for file in files {
        let at = file.display().to_string();
        assert!(as_root(&["rm", &at]).is_some(), "{at}");
    }
    let restored = core.run(&["restore", path], "");
    println!("{}", restored.printed);
    step(&restored, what);
    let after: Vec<_> = files.iter().map(|file| stood(file)).collect();
    assert_eq!(after, before, "{what}: the files as they came back");
}

/// Back up the stack and one service of it, a file of another user that nobody else reads among
/// them, and put each back.
///
/// # Panics
///
/// At the first step that does not come to what it should.
pub(super) fn held(core: &Core, root: &Path) {
    let early = core.run(&["backup"], "");
    assert!(
        !early.succeeded,
        "a backup while it runs:\n{}",
        early.printed
    );
    step(&core.run(&["down", "--yes"], ""), "down");
    let stack = root.join("data/lemonfiber/stack/config");
    let foreign = stack.join("seerr/of-somebody-else");
    let at = foreign.display().to_string();
    assert!(as_root(&["sh", "-c", &format!("echo theirs > '{at}'")]).is_some());
    assert!(as_root(&["chown", FOREIGN, &at]).is_some());
    assert!(as_root(&["chmod", "600", &at]).is_some());
    assert!(
        std::fs::read(&foreign).is_err(),
        "whoever runs this reads the file, so it proves nothing"
    );
    let whole = core.run(&["backup"], "");
    println!("{}", whole.printed);
    step(&whole, "a backup of the whole stack");
    let alone = core.run(&["backup", "--service", "seerr"], "");
    println!("{}", alone.printed);
    step(&alone, "a backup of one service");
    let files = [
        stack.join("jellyfin/data/jellyfin.db"),
        stack.join("seerr/settings.json"),
        foreign,
    ];
    brought_back(core, &filed(&whole), &files, "a restore of the whole stack");
    brought_back(
        core,
        &filed(&alone),
        &files[1..],
        "a restore of one service",
    );
    let up = core.approved_installs(&UP);
    step(&up, "the stack after it");
    let runs = running("this build after a restore", left_out(&up));
    println!("After it {} containers run and are healthy.", runs.len());
}
