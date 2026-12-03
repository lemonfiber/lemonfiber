//! The build's check that the app it embeds is exactly the commit the core pins for it,
//! run against checkouts made here.

#[path = "../../build/app.rs"]
mod app;

include!("../../../lemonfiber-core/src/frontend/kept.rs");

use std::path::{Path, PathBuf};
use std::process::Command;

use app::{as_committed, watched, Checked, Unchecked};
use lemonfiber_fixtures::scratch::Scratch;

/// Where the app sits beneath the core in these checkouts.
const APP: &str = "web";

/// What `git -C dir <args>` prints, with an identity and no signing, so a commit made
/// here needs nothing of the machine's own configuration.
fn git(dir: &Path, args: &[&str]) -> String {
    let done = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=lemonfiber",
            "-c",
            "user.email=lemonfiber@invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .output()
        .unwrap_or_else(|error| unreachable!("git runs here: {error}"));
    assert!(done.status.success(), "git {args:?}: {done:?}");
    String::from_utf8_lossy(&done.stdout).trim().to_owned()
}

/// Writes `text` at `path` beneath `dir`, and the directories on the way.
fn write(dir: &Path, path: &str, text: &str) {
    let at = dir.join(path);
    std::fs::create_dir_all(at.parent().unwrap_or(dir)).unwrap_or_default();
    std::fs::write(at, text).unwrap_or_default();
}

/// A core checkout in `scratch` pinning an app of its own at [`APP`], one commit holding
/// two files and a file its tree keeps for itself.
fn pinned(scratch: &Scratch) -> PathBuf {
    let core = scratch.path().join("core");
    let app = core.join(APP);
    write(&app, "index.html", "<!doctype html>\n");
    write(&app, "assets/app.js", "the app\n");
    write(&app, ".gitattributes", "* -text\n");
    git(&core, &["init", "-q"]);
    git(&app, &["init", "-q"]);
    git(&app, &["add", "-A"]);
    git(&app, &["commit", "-q", "-m", "app"]);
    pin(&core, &git(&app, &["rev-parse", "HEAD"]));
    core
}

/// The core's index pinning `commit` at [`APP`].
fn pin(core: &Path, commit: &str) {
    let entry = format!("160000,{commit},{APP}");
    git(core, &["update-index", "--add", "--cacheinfo", &entry]);
}

fn checked(core: &Path) -> Result<Checked, Unchecked> {
    as_committed(core, Path::new(APP), kept_by_the_tree)
}

fn differing(differs: &[&str]) -> Result<Checked, Unchecked> {
    Err(Unchecked::Differs(
        differs.iter().map(|one| (*one).to_owned()).collect(),
    ))
}

#[test]
fn an_app_exactly_as_pinned_is_embedded() {
    let scratch = Scratch::new("as-pinned");
    assert_eq!(checked(&pinned(&scratch)), Ok(Checked::AsCommitted));
}

#[test]
fn a_file_the_tree_keeps_for_itself_is_neither_embedded_nor_compared() {
    let scratch = Scratch::new("as-pinned-kept");
    let core = pinned(&scratch);
    write(&core.join(APP), ".DS_Store", "the desktop's\n");
    write(&core.join(APP), ".cache/one", "a tool's\n");
    assert_eq!(checked(&core), Ok(Checked::AsCommitted));
}

#[test]
fn an_empty_directory_is_no_app() {
    let scratch = Scratch::new("as-pinned-empty");
    let core = scratch.path().join("core");
    write(&core.join(APP), ".git", "gitdir: nowhere\n");
    assert_eq!(checked(&core), Ok(Checked::Empty));
}

#[test]
fn an_app_directory_that_cannot_be_read_is_refused() {
    let scratch = Scratch::new("as-pinned-absent");
    let outcome = checked(&scratch.path().join("core"));
    assert!(
        matches!(&outcome, Err(Unchecked::Unread(why)) if why.contains(APP)),
        "{outcome:?}"
    );
}

#[test]
fn a_file_changed_added_or_removed_after_the_commit_is_refused_by_name() {
    let scratch = Scratch::new("as-pinned-changed");
    let core = pinned(&scratch);
    let app = core.join(APP);
    write(&app, "assets/app.js", "another app\n");
    write(&app, "extra.js", "never committed\n");
    std::fs::remove_file(app.join("index.html")).unwrap_or_default();
    assert_eq!(
        checked(&core),
        differing(&[
            "assets/app.js is not the commit's",
            "extra.js is not in the commit",
            "index.html is in the commit and would not be embedded",
        ])
    );
}

#[test]
fn a_file_the_commit_holds_as_a_link_is_refused() {
    let scratch = Scratch::new("as-pinned-link");
    let core = pinned(&scratch);
    let app = core.join(APP);
    write(&app, "linked.html", "index.html");
    let target = git(&app, &["hash-object", "-w", "linked.html"]);
    let entry = format!("120000,{target},linked.html");
    git(&app, &["update-index", "--add", "--cacheinfo", &entry]);
    git(&app, &["commit", "-q", "-m", "a link"]);
    pin(&core, &git(&app, &["rev-parse", "HEAD"]));
    assert_eq!(
        checked(&core),
        differing(&["linked.html is not a plain file in the commit"])
    );
}

#[test]
fn a_commit_checked_out_that_the_core_does_not_pin_is_refused_naming_both() {
    let scratch = Scratch::new("as-pinned-moved");
    let core = pinned(&scratch);
    let app = core.join(APP);
    let first = git(&app, &["rev-parse", "HEAD"]);
    write(&app, "assets/app.js", "the next app\n");
    git(&app, &["commit", "-q", "-a", "-m", "next"]);
    let next = git(&app, &["rev-parse", "HEAD"]);
    assert_eq!(
        checked(&core),
        Err(Unchecked::NotPinned {
            pinned: first,
            checked_out: next.clone(),
        })
    );
    pin(&core, &next);
    assert_eq!(checked(&core), Ok(Checked::AsCommitted));
}

#[test]
fn an_app_the_core_pins_no_commit_for_is_refused() {
    let scratch = Scratch::new("as-pinned-unpinned");
    let core = pinned(&scratch);
    git(&core, &["update-index", "--force-remove", APP]);
    let outcome = checked(&core);
    assert!(
        matches!(&outcome, Err(Unchecked::NoPin(why)) if why.contains("pins no commit at web")),
        "{outcome:?}"
    );
}

#[test]
fn an_app_beneath_no_core_checkout_is_refused() {
    let scratch = Scratch::new("as-pinned-no-core");
    let core = pinned(&scratch);
    std::fs::remove_dir_all(core.join(".git")).unwrap_or_default();
    let outcome = checked(&core);
    assert!(
        matches!(&outcome, Err(Unchecked::NoPin(why)) if why.contains("is not the top of a checkout")),
        "{outcome:?}"
    );
}

#[test]
fn an_app_that_is_not_a_checkout_of_its_own_is_refused() {
    let scratch = Scratch::new("as-pinned-copied");
    let core = pinned(&scratch);
    std::fs::remove_dir_all(core.join(APP).join(".git")).unwrap_or_default();
    let outcome = checked(&core);
    assert!(
        matches!(&outcome, Err(Unchecked::NoCheckout(why)) if why.contains("checkout of its own")),
        "{outcome:?}"
    );
}

#[test]
fn a_checkout_with_no_commit_is_refused_with_what_git_said() {
    let scratch = Scratch::new("as-pinned-uncommitted");
    let core = scratch.path().join("core");
    let app = core.join(APP);
    write(&app, "index.html", "<!doctype html>\n");
    git(&core, &["init", "-q"]);
    git(&app, &["init", "-q"]);
    pin(&core, "0123456789abcdef0123456789abcdef01234567");
    let outcome = checked(&core);
    assert!(
        matches!(&outcome, Err(Unchecked::Unanswered(why)) if why.contains("rev-parse")),
        "{outcome:?}"
    );
}

#[test]
fn an_app_of_more_files_than_one_question_holds_is_compared_whole() {
    let scratch = Scratch::new("as-pinned-many");
    let core = pinned(&scratch);
    let app = core.join(APP);
    for one in 0..150 {
        write(&app, &format!("assets/{one}.js"), &format!("part {one}\n"));
    }
    git(&app, &["add", "-A"]);
    git(&app, &["commit", "-q", "-m", "many"]);
    pin(&core, &git(&app, &["rev-parse", "HEAD"]));
    assert_eq!(checked(&core), Ok(Checked::AsCommitted));
    write(&app, "assets/149.js", "changed\n");
    assert_eq!(
        checked(&core),
        differing(&["assets/149.js is not the commit's"])
    );
}

/// Every file beneath `paths`, with what it holds.
fn held(paths: &[PathBuf]) -> Vec<(PathBuf, Vec<u8>)> {
    let mut held = Vec::new();
    let mut left = paths.to_vec();
    while let Some(path) = left.pop() {
        if let Ok(entries) = std::fs::read_dir(&path) {
            left.extend(entries.flatten().map(|entry| entry.path()));
        } else {
            let bytes = std::fs::read(&path).unwrap_or_default();
            held.push((path, bytes));
        }
    }
    held.sort();
    held
}

/// Whether `moving` changes a file the build watches in the checkouts at `core`.
fn seen(core: &Path, moving: impl FnOnce()) -> bool {
    let watching = watched(core, Path::new(APP));
    let before = held(&watching);
    moving();
    held(&watching) != before
}

#[test]
fn the_build_watches_only_what_is_there() {
    let scratch = Scratch::new("as-pinned-watched");
    let core = pinned(&scratch);
    let watching = watched(&core, Path::new(APP));
    for path in &watching {
        assert!(path.exists(), "{} is not there", path.display());
    }
    assert!(
        watching.iter().any(|path| path.ends_with("index")),
        "{watching:?}"
    );
    assert!(
        watching.iter().any(|path| path.ends_with("HEAD")),
        "{watching:?}"
    );
    assert!(
        watching.iter().any(|path| path.ends_with("refs")),
        "{watching:?}"
    );
}

#[test]
fn the_build_runs_again_when_a_commit_is_made_on_the_branch_checked_out() {
    let scratch = Scratch::new("as-pinned-branch");
    let core = pinned(&scratch);
    let app = core.join(APP);
    let head = app.join(".git").join("HEAD");
    let named = std::fs::read(&head).unwrap_or_default();
    assert!(seen(&core, || {
        git(&app, &["commit", "-q", "--allow-empty", "-m", "next"]);
    }));
    assert_eq!(std::fs::read(&head).unwrap_or_default(), named);
    git(&app, &["pack-refs", "--all"]);
    assert!(seen(&core, || {
        git(
            &app,
            &["commit", "-q", "--allow-empty", "-m", "after packing"],
        );
    }));
}

#[test]
fn the_build_runs_again_when_a_commit_is_made_with_no_branch_checked_out() {
    let scratch = Scratch::new("as-pinned-detached");
    let core = pinned(&scratch);
    let app = core.join(APP);
    git(&app, &["checkout", "-q", "--detach"]);
    assert!(seen(&core, || {
        git(&app, &["commit", "-q", "--allow-empty", "-m", "detached"]);
    }));
}

#[test]
fn the_build_runs_again_when_the_pin_moves() {
    let scratch = Scratch::new("as-pinned-pin");
    let core = pinned(&scratch);
    let app = core.join(APP);
    git(&app, &["commit", "-q", "--allow-empty", "-m", "next"]);
    let next = git(&app, &["rev-parse", "HEAD"]);
    assert!(seen(&core, || pin(&core, &next)));
}

#[test]
fn an_app_that_is_not_a_checkout_of_its_own_watches_only_the_pin() {
    let scratch = Scratch::new("as-pinned-watched-copy");
    let core = pinned(&scratch);
    std::fs::remove_dir_all(core.join(APP).join(".git")).unwrap_or_default();
    let watching = watched(&core, Path::new(APP));
    assert_eq!(watching.len(), 1, "{watching:?}");
    assert!(
        watching.iter().all(|path| path.ends_with("index")),
        "{watching:?}"
    );
}
