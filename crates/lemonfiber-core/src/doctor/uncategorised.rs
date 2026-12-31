//! Where each download client puts a download somebody adds without a category.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::targets::{managed_fillers, project_directory};
use crate::app::Ctx;
use crate::seed::run::uncategorised::{Landing, Lands};

/// The name this check's findings carry.
const CHECK: &str = "services.uncategorised";

/// The heading an operator reads this under.
const TITLE: &str = "Where a download without a category lands";

/// Why nothing is reported where there is no client to ask.
const NO_CLIENT: &str = "lemonfiber manages no download client here";

/// Why nothing is reported where every client answers and none names the folder.
const UNSAID: &str = "no download client here says which folder it puts such a download in";

/// Why nothing is reported where the stack cannot be read.
const UNREAD: &str = "the stack cannot be read, so its download clients are not known";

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
        landings(&self.ctx)
            .await
            .map_or_else(|| vec![skipped(UNREAD)], findings)
    }
}

/// What is known of every download client lemonfiber manages; none where the stack cannot be
/// read.
async fn landings(ctx: &Ctx) -> Option<Vec<Landing>> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    let project = project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let fillers = managed_fillers(ctx, &manifest, project.as_deref());
    Some(crate::seed::run::uncategorised::landings(ctx, &fillers).await)
}

/// One finding for each of `landings` something is to be said of, none of them a fault, and
/// one skipped where there is none. A client nothing is known of is skipped by name, and one
/// that answers without the folder is not named at all.
fn findings(landings: Vec<Landing>) -> Vec<Finding> {
    if landings.is_empty() {
        return vec![skipped(NO_CLIENT)];
    }
    let said: Vec<Finding> = landings
        .into_iter()
        .filter_map(|landing| {
            verdict(landing.lands, &landing.name)
                .map(|verdict| found(verdict).about(&landing.service))
        })
        .collect();
    if said.is_empty() {
        return vec![skipped(UNSAID)];
    }
    said
}

/// What `lands` comes to for the client `name`; nothing where the client has not said.
fn verdict(lands: Lands, name: &str) -> Option<Verdict> {
    match lands {
        Lands::Beneath => Some(Verdict::Pass { note: None }),
        Lands::Outside(note) => Some(Verdict::Pass { note: Some(note) }),
        Lands::Unsaid => None,
        Lands::Unknown(why) => Some(Verdict::Skipped {
            reason: format!("nothing is known of {name}: {why}"),
        }),
    }
}

/// The finding that nothing is reported, for `reason`.
fn skipped(reason: &str) -> Finding {
    found(Verdict::Skipped {
        reason: reason.to_owned(),
    })
}

/// The finding that comes to `verdict`.
fn found(verdict: Verdict) -> Finding {
    Finding::in_category(Category::Services, CHECK, TITLE, verdict)
}

#[cfg(test)]
mod tests;
