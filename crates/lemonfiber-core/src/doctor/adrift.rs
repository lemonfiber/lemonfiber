//! Which volumes nobody named no container has, where a plugin people put things in is
//! installed: their files may lie in one of them, and nothing says whose any of them is.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::Ctx;
use crate::app::project::{sparing, unrecorded};

/// The name this check and anything answering it share.
pub(crate) const CHECK: &str = "storage.volumes-adrift";

/// The heading an operator reads this under.
const TITLE: &str = "Docker volumes without a name that no container has";

/// How to find them.
const LISTING: &str = "docker volume ls --filter dangling=true";

/// Counts the volumes no container has.
pub(crate) struct AdriftCheck {
    /// The machine asked.
    ctx: Ctx,
}

impl AdriftCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for AdriftCheck {
    fn category(&self) -> Category {
        Category::Storage
    }

    async fn run(&self) -> Vec<Finding> {
        found(&self.ctx).await
    }
}

/// What is found of the volumes on the machine `ctx` is.
async fn found(ctx: &Ctx) -> Vec<Finding> {
    if !sparing::is_marked(ctx) {
        return Vec::new();
    }
    let verdict = match unrecorded(ctx).await {
        Ok(volumes) => Verdict::Pass {
            note: Some(told(volumes.len())),
        },
        Err(failure) => Verdict::Skipped {
            reason: format!("Docker did not say which volumes there are: {failure}"),
        },
    };
    vec![Finding::in_category(
        Category::Storage,
        CHECK,
        TITLE,
        verdict,
    )]
}

/// What is said of `count` volumes.
fn told(count: usize) -> String {
    if count == 0 {
        return "there are none".to_owned();
    }
    format!(
        "there are {count}, and they may hold files. lemonfiber did not look inside them and \
         cannot tell whose they are. To find them: {LISTING}"
    )
}

#[cfg(test)]
mod tests;
