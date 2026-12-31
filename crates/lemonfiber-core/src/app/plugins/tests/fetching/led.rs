//! What root's git does where the operator changes the checkout between two of its steps.

use std::os::unix::fs::chown;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use async_trait::async_trait;

use super::*;
use crate::ports::process::{Output, Runner};

/// The user and group the data directory belongs to.
const OPERATOR: (u32, u32) = (1000, 1001);

/// Git itself, fetching from the repository `from` on this machine, and, once it has fetched,
/// the operator putting `planted` in the place of the repository it fetched into.
struct Raced {
    from: PathBuf,
    planted: PathBuf,
    outcome: std::sync::Mutex<Vec<bool>>,
}

/// Whether `program` ended well.
fn ran(program: &mut Command) -> bool {
    program.output().is_ok_and(|ended| ended.status.success())
}

/// Git as the operator starts it with sudo, which has it take a directory of theirs for one it
/// may work in.
fn by_sudo() -> Command {
    let mut git = Command::new("git");
    git.env("SUDO_UID", OPERATOR.0.to_string());
    git
}

/// What a program that ended well, or badly, comes to.
fn ended(well: bool) -> Output {
    Output {
        status: Some(i32::from(!well)),
        stdout: String::new(),
        stderr: String::new(),
    }
}

impl Raced {
    /// The operator moves the repository in `at` away and puts their own there.
    fn replaced(&self, at: &Path) -> bool {
        let program = format!(
            "mv '{at}/.git' '{at}/away' && cp -R '{planted}' '{at}/.git'",
            at = at.display(),
            planted = self.planted.display()
        );
        let mut shell = Command::new("/bin/sh");
        shell.args(["-c", &program]);
        if as_root() {
            shell.uid(OPERATOR.0).gid(OPERATOR.1);
        }
        ran(&mut shell)
    }
}

#[async_trait]
impl Runner for Raced {
    async fn run(&self, _argv: &[String]) -> Result<Output, Failure> {
        Ok(ended(true))
    }

    async fn run_with(&self, argv: &[String], env: &[(String, String)]) -> Result<Output, Failure> {
        let asked = lemonfiber_fixtures::git::asked_of(argv);
        let words: Vec<&str> = asked.iter().map(String::as_str).collect();
        if let ["-C", at, "fetch", ..] = words.as_slice() {
            let from = self.from.display().to_string();
            let mut git = by_sudo();
            let fetched = ran(git.args(["-C", at, "fetch", "-q", &from, "HEAD"]));
            assert!(fetched, "git fetches from the repository this test made");
            let replaced = self.replaced(Path::new(at));
            let _ = self.outcome.lock().map(|mut held| held.push(replaced));
            return Ok(ended(true));
        }
        let mut git = by_sudo();
        git.args(argv.iter().skip(1));
        git.envs(env.iter().map(|(name, value)| (name, value)));
        Ok(ended(ran(&mut git)))
    }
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

    let raced = Arc::new(Raced {
        from,
        planted,
        outcome: std::sync::Mutex::new(Vec::new()),
    });
    let mut ctx = ctx("git-raced-home");
    ctx.seams.runner = raced.clone();
    if let Some(paths) = crate::app::targets::layout(&ctx) {
        assert!(std::fs::create_dir_all(paths.data_dir()).is_ok());
        if as_root() {
            assert!(chown(paths.data_dir(), Some(OPERATOR.0), Some(OPERATOR.1)).is_ok());
        }
    }

    let _ = from_git(&ctx, &format!("https://example.org/plugin-komga@{HEAD}")).await;

    let replaced = raced
        .outcome
        .lock()
        .map(|held| held.clone())
        .unwrap_or_default();
    assert!(!replaced.is_empty(), "nothing was fetched");
    if as_root() {
        assert!(replaced.iter().all(|one| !one), "{replaced:?}");
        assert!(!marker.exists());
    }
}
