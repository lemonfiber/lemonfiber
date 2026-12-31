//! Where each download client puts a download somebody adds without a category.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::targets::{managed_fillers, project_directory};
use crate::app::Ctx;
use crate::seed::run::uncategorised::Landing;

/// The name this check's findings carry.
const CHECK: &str = "services.uncategorised";

/// The heading an operator reads this under.
const TITLE: &str = "Where a download without a category lands";

/// Why nothing is reported where no client says which folder it is.
const UNSAID: &str = "no download client here says which folder it puts such a download in";

/// Reports each download client's folder for downloads without a category.
pub(crate) struct UncategorisedCheck {
    /// The machine asked.
    ctx: Ctx,
}

impl UncategorisedCheck {
    /// A check of the download clients of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for UncategorisedCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        findings(landings(&self.ctx).await)
    }
}

/// Where every download client lemonfiber manages puts such a download, as each says; none
/// where the stack cannot be read.
async fn landings(ctx: &Ctx) -> Vec<Landing> {
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return Vec::new();
    };
    let project = project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let fillers = managed_fillers(ctx, &manifest, project.as_deref());
    crate::seed::run::uncategorised::landings(ctx, &fillers).await
}

/// One finding for each of `landings`, none of them a fault, and one skipped where there is
/// none.
fn findings(landings: Vec<Landing>) -> Vec<Finding> {
    if landings.is_empty() {
        return vec![found(Verdict::Skipped {
            reason: UNSAID.to_owned(),
        })];
    }
    landings
        .into_iter()
        .map(|landing| found(Verdict::Pass { note: landing.note }).about(&landing.service))
        .collect()
}

/// The finding that comes to `verdict`.
fn found(verdict: Verdict) -> Finding {
    Finding::in_category(Category::Services, CHECK, TITLE, verdict)
}

#[cfg(test)]
mod tests;
