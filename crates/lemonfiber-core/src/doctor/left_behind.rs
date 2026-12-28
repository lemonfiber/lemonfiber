//! Whether each service running inside another's network is in the one that service has now,
//! or was left in one that is gone when that service was started again.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::project::behind::{read, Networks};
use crate::app::Ctx;
use crate::error::codes::stack::LEFT_BEHIND;
use crate::error::{Problem, Remedy};
use crate::fence::asking::Engine;

/// The name this check and anything answering it share.
const CHECK: &str = "services.left-behind";

/// The heading an operator reads this under.
const TITLE: &str = "Services in a network that is gone";

/// Reads the network of each service running inside another's.
pub(crate) struct LeftBehindCheck {
    /// The machine asked.
    ctx: Ctx,
    /// The fence's image this build pins, where it pins one.
    image: Option<&'static str>,
}

impl LeftBehindCheck {
    /// A check of the machine `ctx` is, running `image` in each network.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx, image: Option<&'static str>) -> Self {
        Self { ctx, image }
    }

    /// What reading the networks came to.
    async fn verdict(&self) -> Verdict {
        let engine = Engine {
            program: self.ctx.seams.program.as_ref(),
            fetching: None,
        };
        match read(&self.ctx, engine, self.image, &[]).await {
            Ok(networks) => said(&networks),
            Err(why) => unread(&why),
        }
    }
}

/// What `networks` amount to.
fn said(networks: &Networks) -> Verdict {
    if !networks.behind.is_empty() {
        let named: Vec<String> = networks
            .behind
            .iter()
            .map(|one| format!("{} in {}'s", one.service, one.host))
            .collect();
        return Verdict::Fail(Problem::declared(
            LEFT_BEHIND,
            format!("Left in a network that is gone: {}", named.join(", ")),
        ));
    }
    if let Some((service, why)) = networks.unread.first() {
        return unread(&format!("{service}: {why}"));
    }
    if networks.inside == 0 {
        return Verdict::Skipped {
            reason: "no service runs in the network of another".to_owned(),
        };
    }
    Verdict::Pass { note: None }
}

/// The verdict where a network could not be read.
fn unread(why: &str) -> Verdict {
    Verdict::Unverified {
        reason: format!(
            "whether each service that runs in another's network still has one is not known: {why}"
        ),
        remedy: Remedy::new("Run lemonfiber up, then check again").with_detail("lemonfiber up"),
    }
}

#[async_trait]
impl Check for LeftBehindCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            self.verdict().await,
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
