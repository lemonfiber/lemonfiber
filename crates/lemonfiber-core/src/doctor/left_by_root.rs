//! Whether a file or directory of root's stands among lemonfiber's own, in a directory that
//! belongs to somebody else, and what gives each back.

use std::collections::BTreeMap;
use std::path::PathBuf;

use async_trait::async_trait;
use lemonfiber_platform::fs::{left_by_root, owned, Owned};

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::Ctx;
use crate::error::codes::config::LEFT_BY_ROOT;
use crate::error::{Problem, Remedy};

/// The name this check and anything answering it share.
const CHECK: &str = "config.left-by-root";

/// The heading an operator reads this under.
const TITLE: &str = "Files of root's among lemonfiber's own";

/// The directories beneath the stack's that are the services' own.
const SERVICES: [&str; 2] = ["config", "mounts"];

/// Reads whose each file among lemonfiber's own is.
pub(crate) struct LeftByRootCheck {
    /// Lemonfiber's own directories.
    own: Vec<PathBuf>,
    /// What is beneath them and the services'.
    apart: Vec<PathBuf>,
}

impl LeftByRootCheck {
    /// A check of the directories `ctx` keeps lemonfiber's own files in.
    #[must_use]
    pub(crate) fn of(ctx: &Ctx) -> Self {
        let stack = crate::app::project::directory(ctx);
        let paths = crate::app::targets::layout(ctx);
        let kept = paths.map(|paths| [paths.config_dir().to_owned(), paths.data_dir().to_owned()]);
        Self {
            own: kept.into_iter().flatten().chain(stack.clone()).collect(),
            apart: stack
                .iter()
                .flat_map(|stack| SERVICES.map(|one| stack.join(one)))
                .collect(),
        }
    }

    /// Everything of root's found, by whoever it goes back to.
    fn found(&self) -> BTreeMap<PathBuf, Owned> {
        self.own
            .iter()
            .flat_map(|own| left_by_root(own, &self.apart, owned))
            .collect()
    }
}

/// What `found`, each with whoever it goes back to, comes to.
fn verdict(found: BTreeMap<PathBuf, Owned>) -> Verdict {
    if found.is_empty() {
        return Verdict::Pass { note: None };
    }
    let mut to: BTreeMap<(u32, u32), Vec<String>> = BTreeMap::new();
    for (at, owner) in found {
        let named = to.entry((owner.uid, owner.gid)).or_default();
        named.push(at.display().to_string());
    }
    let named: Vec<&str> = to.values().flatten().map(String::as_str).collect();
    let mut problem = Problem::declared(
        LEFT_BY_ROOT,
        format!("These belong to root: {}", named.join(", ")),
    );
    for ((uid, gid), named) in &to {
        let named: Vec<String> = named.iter().map(|at| crate::shell::posix(at)).collect();
        problem = problem.or_try(
            Remedy::new(format!("Give them back to {uid}:{gid}"))
                .with_detail(format!("sudo chown -hR {uid}:{gid} {}", named.join(" "))),
        );
    }
    Verdict::Fail(problem)
}

#[async_trait]
impl Check for LeftByRootCheck {
    fn category(&self) -> Category {
        Category::Config
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Config,
            CHECK,
            TITLE,
            verdict(self.found()),
        )]
    }

    fn reports(&self) -> Option<Reported> {
        Some(Reported {
            check: CHECK.to_owned(),
            service: None,
            origin: crate::origin::Origin::Bundled,
        })
    }
}

#[cfg(test)]
mod tests;
