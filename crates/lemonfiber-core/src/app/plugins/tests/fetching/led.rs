//! What root's git does where the operator changes the checkout between two of its steps.

use std::os::unix::fs::chown;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::Command;

use lemonfiber_fixtures::git::raced::Raced;

use super::*;

/// The user and group the data directory belongs to.
const OPERATOR: (u32, u32) = (1000, 1001);

/// Whether `program` ended well.
fn ran(program: &mut Command) -> bool {
    program.output().is_ok_and(|ended| ended.status.success())
}

/// The operator moves the repository in `at` away and puts the one at `planted` there; whether
/// they could.
fn replaced(at: &Path, planted: &Path) -> bool {
    let program = format!(
        "mv '{at}/.git' '{at}/away' && cp -R '{planted}' '{at}/.git'",
        at = at.display(),
        planted = planted.display()
    );
    let mut shell = Command::new("/bin/sh");
    shell.args(["-c", &program]);
    if as_root() {
        shell.uid(OPERATOR.0).gid(OPERATOR.1);
    }
    ran(&mut shell)
}

/// A repository at `at` holding a plugin's manifest in one commit.
fn committed(at: &Path) {
    assert!(std::fs::create_dir_all(at).is_ok());
    assert!(std::fs::write(at.join("plugin.toml"), MANIFEST).is_ok());
    let git = |args: &[&str]| {
        let named = ["-c", "user.name=a", "-c", "user.email=a@example.org"];
        ran(Command::new("git").arg("-C").arg(at).args(named).args(args))
    };
    assert!(git(&["init", "-q"]) && git(&["add", "."]));
    assert!(git(&[
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-q",
        "-m",
        "one"
    ]));
}

/// The directories of lemonfiber's own that `ctx` keeps, made, and the operator's where root runs
/// this.
fn operators(ctx: &Ctx) {
    if let Some(paths) = crate::app::targets::layout(ctx) {
        assert!(std::fs::create_dir_all(paths.data_dir()).is_ok());
        if as_root() {
            for theirs in [paths.config_dir(), paths.data_dir()] {
                assert!(chown(theirs, Some(OPERATOR.0), Some(OPERATOR.1)).is_ok());
            }
        }
    }
}

/// Where root installs, the operator cannot put a repository of their own in the checkout's
/// place between the fetch and the checkout, and nothing one of theirs names is run by root.
#[tokio::test]
async fn root_runs_nothing_the_operator_puts_in_a_checkout_while_it_is_fetched() {
    let dir = lemonfiber_fixtures::scratch::Scratch::unmade("git-raced");
    let (from, planted) = (dir.join("from"), dir.join("planted"));
    committed(&from);
    let marker = dir.join("ran");
    assert!(ran(Command::new("cp")
        .arg("-R")
        .arg(from.join(".git"))
        .arg(&planted)));
    assert!(std::fs::remove_file(planted.join("index")).is_ok());
    let filter = format!(
        "\n[filter \"x\"]\n\tsmudge = \"id -u > '{}'; cat\"\n",
        marker.display()
    );
    let held = std::fs::read_to_string(planted.join("config")).unwrap_or_default();
    assert!(std::fs::write(planted.join("config"), held + &filter).is_ok());
    assert!(std::fs::create_dir_all(planted.join("info")).is_ok());
    assert!(std::fs::write(planted.join("info/attributes"), "* filter=x\n").is_ok());
    let named = std::fs::read_to_string(planted.join("HEAD")).unwrap_or_default();
    let branch = named.trim().trim_start_matches("ref: ");
    assert!(std::fs::copy(planted.join(branch), planted.join("FETCH_HEAD")).is_ok());

    let raced = Arc::new(Raced::from(from, Some(OPERATOR.0), move |at| {
        replaced(at, &planted)
    }));
    let mut ctx = ctx("git-raced-home");
    ctx.seams.runner = raced.clone();
    operators(&ctx);

    let _ = from_git(&ctx, &format!("https://example.org/plugin-komga@{HEAD}")).await;

    let replaced = raced.outcome();
    assert!(!replaced.is_empty(), "nothing was fetched");
    assert!(replaced.iter().all(|(fetched, _)| *fetched), "{replaced:?}");
    if as_root() {
        assert!(replaced.iter().all(|(_, one)| !one), "{replaced:?}");
        assert!(!marker.exists());
    }
}

/// Root that nobody started with sudo installs from git too, though the data directory is the
/// operator's: git takes a directory for one it may work in only where it is root's own then.
#[tokio::test]
async fn root_without_sudo_installs_from_git_beside_the_operators_directories() {
    let dir = lemonfiber_fixtures::scratch::Scratch::unmade("git-no-sudo");
    let from = dir.join("from");
    committed(&from);
    let raced = Arc::new(Raced::from(from, None, |_| true));
    let mut ctx = ctx("git-no-sudo-home");
    ctx.seams.runner = raced.clone();
    operators(&ctx);

    let installed = from_git(&ctx, &format!("https://example.org/plugin-komga@{HEAD}")).await;

    assert_eq!(raced.outcome(), [(true, true)]);
    assert!(installed.is_ok(), "{installed:?}");
}
