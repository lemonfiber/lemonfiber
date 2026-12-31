//! Whether a file or directory of root's stands among lemonfiber's own, in a directory that
//! belongs to somebody else, and what gives each back.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::Metadata;
use std::path::PathBuf;

use async_trait::async_trait;
use lemonfiber_platform::fs::{self, left_by_root, owned, Left, Looked, Owned};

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
    /// What may be beneath them and is the services' or the household's.
    apart: Vec<PathBuf>,
    /// Who a file belongs to, as it is read.
    whose: fn(&Metadata) -> Option<Owned>,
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
                .chain(ctx.settings.data_root.clone())
                .collect(),
            whose: owned,
        }
    }

    /// Each file of root's found that this run may not open, alone or in a directory of root's.
    pub(crate) fn refused(&self) -> Vec<PathBuf> {
        let closed = |at: &PathBuf| fs::refused(at).is_some();
        let (found, _) = self.found();
        found
            .into_values()
            .flat_map(|left| {
                if !left.whole {
                    return vec![left.at];
                }
                let within = fs::plain_files(&left.at, |_| false).unwrap_or_default();
                within.iter().map(|one| left.at.join(one)).collect()
            })
            .filter(closed)
            .collect()
    }

    /// Everything of root's found, by where it stands, and what could not be looked into.
    fn found(&self) -> (BTreeMap<PathBuf, Left>, BTreeSet<PathBuf>) {
        let looked: Vec<Looked> = self
            .own
            .iter()
            .map(|own| left_by_root(own, &self.apart, self.whose))
            .collect();
        let unread = looked.iter().flat_map(|one| one.unread.clone()).collect();
        let left = looked.into_iter().flat_map(|one| one.left);
        (left.map(|left| (left.at.clone(), left)).collect(), unread)
    }
}

/// `paths` as one sentence names them.
fn listed<'a>(paths: impl IntoIterator<Item = &'a PathBuf>) -> String {
    let named: Vec<String> = paths
        .into_iter()
        .map(|at| at.display().to_string())
        .collect();
    named.join(", ")
}

/// What `found`, each with whoever it goes back to, and `unread`, which could not be looked
/// into, come to.
fn verdict(found: &BTreeMap<PathBuf, Left>, unread: &BTreeSet<PathBuf>) -> Verdict {
    if found.is_empty() {
        return if unread.is_empty() {
            Verdict::Pass { note: None }
        } else {
            Verdict::Unverified {
                reason: format!("these could not be looked into: {}", listed(unread)),
                remedy: Remedy::new(
                    "Look at whose they are, and open them to whoever runs lemonfiber",
                ),
            }
        };
    }
    let mut to: BTreeMap<(u32, u32), Vec<&Left>> = BTreeMap::new();
    for left in found.values() {
        to.entry((left.to.uid, left.to.gid)).or_default().push(left);
    }
    let mut problem = Problem::declared(
        LEFT_BY_ROOT,
        format!("These belong to root: {}", listed(found.keys())),
    );
    if !unread.is_empty() {
        problem = problem.with_detail(format!(
            "These could not be looked into: {}",
            listed(unread)
        ));
    }
    for (owner, left) in &to {
        problem = problem.or_try(crate::config::store::given_back(*owner, left));
    }
    Verdict::Fail(
        problem.or_try(
            Remedy::new("Look again after that, for what could not be read until then")
                .with_detail("lemonfiber doctor"),
        ),
    )
}

#[async_trait]
impl Check for LeftByRootCheck {
    fn category(&self) -> Category {
        Category::Config
    }

    async fn run(&self) -> Vec<Finding> {
        let (found, unread) = self.found();
        vec![Finding::in_category(
            Category::Config,
            CHECK,
            TITLE,
            verdict(&found, &unread),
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
