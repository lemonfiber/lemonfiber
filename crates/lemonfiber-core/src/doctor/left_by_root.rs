//! Whether a file or directory of root's stands among lemonfiber's own, in a directory that
//! belongs to somebody else, and what gives each back.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::Metadata;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lemonfiber_platform::fs::{self, left_by_root, owned, Left, Looked, Owned};

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::engine::LOCKFILE;
use crate::app::plugins::fetching::CHECKOUTS;
use crate::app::project::WRITTEN;
use crate::app::targets::held_beneath;
use crate::app::Ctx;
use crate::config::held::beside;
use crate::config::paths::{Paths, MATERIALISED};
use crate::error::codes::config::LEFT_BY_ROOT;
use crate::error::{Problem, Remedy};
use crate::materialised::Materialised;
use crate::stored::every;

/// The name this check and anything answering it share.
const CHECK: &str = "config.left-by-root";

/// The heading an operator reads this under.
const TITLE: &str = "Files of root's among lemonfiber's own";

/// The places among what lemonfiber keeps that the services keep their own files in.
const SERVICES: [&str; 2] = ["stack", "service_config"];

/// Reads whose each file of lemonfiber's own is.
pub(crate) struct LeftByRootCheck {
    /// Each file and directory lemonfiber keeps, and nothing a service does.
    own: BTreeSet<PathBuf>,
    /// Who a file belongs to, as it is read.
    whose: fn(&Metadata) -> Option<Owned>,
}

impl LeftByRootCheck {
    /// A check of what lemonfiber itself keeps for `ctx`.
    #[must_use]
    pub(crate) fn of(ctx: &Ctx) -> Self {
        let kept = crate::app::targets::layout(ctx).map(|paths| kept(&paths));
        let written = crate::app::project::directory(ctx).map(|stack| written(ctx, &stack));
        let own = kept.into_iter().chain(written).flatten().collect();
        Self { own, whose: owned }
    }

    /// What of root's was found that this run may not open, each file and each directory, and a
    /// directory that holds one.
    pub(crate) fn refused(&self) -> Vec<Left> {
        let (found, _) = self.found();
        found.into_values().filter(closed).collect()
    }

    /// Everything of root's found, by where it stands, and what could not be looked into.
    fn found(&self) -> (BTreeMap<PathBuf, Left>, BTreeSet<PathBuf>) {
        let looked: Vec<Looked> = self
            .own
            .iter()
            .map(|own| left_by_root(own, &[], self.whose))
            .collect();
        let unread = looked.iter().flat_map(|one| one.unread.clone()).collect();
        let left = looked.into_iter().flat_map(|one| one.left);
        (left.map(|left| (left.at.clone(), left)).collect(), unread)
    }
}

/// Each file and directory lemonfiber keeps in the layout `paths`, with what is held while one is
/// changed or served, where it fetches plugins to, and the operator's overlay, which it reads.
fn kept(paths: &Paths) -> Vec<PathBuf> {
    let own = every().filter(|one| !SERVICES.contains(&one.accessor));
    let named = [LOCKFILE, crate::overlay::FILE]
        .into_iter()
        .chain(crate::listener::LOCKS)
        .map(|name| paths.config_dir().join(name));
    own.map(|one| (one.at)(paths))
        .flat_map(|at| [beside(&at), at])
        .chain(named)
        .chain([paths.data_dir().join(CHECKOUTS)])
        .collect()
}

/// Each file lemonfiber writes in the directory `stack` itself: the project, and what it shipped
/// that is in no service's directory.
fn written(ctx: &Ctx, stack: &Path) -> Vec<PathBuf> {
    let shipped: Materialised = crate::app::record::beside(ctx, MATERIALISED);
    let own = shipped
        .paths()
        .map(Path::new)
        .filter(|one| held_beneath(stack, one) == stack);
    WRITTEN
        .into_iter()
        .chain([crate::project::LABELS])
        .map(Path::new)
        .chain(own)
        .map(|one| stack.join(one))
        .collect()
}

/// Whether this run may not open `left`, or something in it where it is given back whole.
fn closed(left: &Left) -> bool {
    let within = |one: PathBuf| fs::refused(left.at.join(one)).is_some();
    fs::refused(&left.at).is_some()
        || left.whole
            && fs::plain_files(&left.at, |_| false)
                .map_or(true, |files| files.into_iter().any(within))
}

/// What gives each of `left` back, one remedy for each owner.
pub(crate) fn giving_back<'a>(left: impl IntoIterator<Item = &'a Left>) -> Vec<Remedy> {
    let mut to: BTreeMap<(u32, u32), Vec<&Left>> = BTreeMap::new();
    for left in left {
        to.entry((left.to.uid, left.to.gid)).or_default().push(left);
    }
    to.iter()
        .map(|(owner, left)| crate::config::store::given_back(*owner, left))
        .collect()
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
    for remedy in giving_back(found.values()) {
        problem = problem.or_try(remedy);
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
