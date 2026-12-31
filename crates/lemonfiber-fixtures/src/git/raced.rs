//! Git itself, with somebody else at work in what it fetched into before its next step.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use async_trait::async_trait;
use lemonfiber_ports::process::{Environment, Failure, Output, Runner};

use super::{asked_of, read};
use crate::support::{refused, spoke};

/// What somebody else does to the directory git just fetched into, and whether it was done.
type Meddling = Box<dyn Fn(&Path) -> bool + Send + Sync>;

/// Git as this machine has it, fetching from a repository on this machine whatever address it
/// is given.
pub struct Raced {
    /// The repository each fetch is from.
    from: PathBuf,
    /// The user git is told it was started for with sudo, where it was.
    user: Option<u32>,
    /// What is done after each fetch.
    meddling: Meddling,
    /// Whether each fetch ended well, and whether it was done then.
    outcome: Mutex<Vec<(bool, bool)>>,
}

impl Raced {
    /// Git fetching from `from`, started with sudo by `user` where one is named, with `meddling`
    /// done to the directory of each fetch once it ended.
    #[must_use]
    pub fn from(
        from: PathBuf,
        user: Option<u32>,
        meddling: impl Fn(&Path) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            from,
            user,
            meddling: Box::new(meddling),
            outcome: Mutex::new(Vec::new()),
        }
    }

    /// Whether each fetch ended well, and whether what was to be done after it was.
    #[must_use]
    pub fn outcome(&self) -> Vec<(bool, bool)> {
        read(&self.outcome)
    }

    /// How `argv` ended, run with `env`, every program but git ending well unrun: a fetch from the repository here, and what is done after
    /// it, or git as it was asked for.
    fn answered(&self, argv: &[String], env: &Environment) -> Output {
        if argv.first().map(String::as_str) != Some("git") {
            return spoke("");
        }
        let asked = asked_of(argv);
        let words: Vec<&str> = asked.iter().map(String::as_str).collect();
        let ["-C", at, "fetch", ..] = words.as_slice() else {
            let whole: Vec<&str> = argv.iter().skip(1).map(String::as_str).collect();
            return self.git(&whole, env);
        };
        let from = self.from.display().to_string();
        let fetched = self.git(&["-C", at, "fetch", "-q", &from, "HEAD"], env);
        let meddled = (self.meddling)(Path::new(at));
        crate::noted(&self.outcome, (fetched.status == Some(0), meddled));
        fetched
    }

    /// Git, started with `args` and `env`, and how it ended.
    fn git(&self, args: &[&str], env: &Environment) -> Output {
        let mut git = Command::new("git");
        git.args(args).env_clear();
        let held = |name: &str| std::env::var_os(name).map(|value| (name.to_owned(), value));
        git.envs(env.passed.iter().filter_map(|name| held(name)));
        git.envs(env.set.iter().map(|(name, value)| (name, value)));
        git.envs(self.user.map(|user| ("SUDO_UID", user.to_string())));
        let ended = git.output().is_ok_and(|ended| ended.status.success());
        if ended {
            spoke("")
        } else {
            refused("git did not end well")
        }
    }
}

#[async_trait]
impl Runner for Raced {
    async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
        let passed = vec!["PATH"];
        let env = Environment {
            passed,
            ..Environment::default()
        };
        self.run_with(argv, &env).await
    }

    async fn run_with(&self, argv: &[String], env: &Environment) -> Result<Output, Failure> {
        Ok(self.answered(argv, env))
    }
}

#[cfg(test)]
mod tests;
