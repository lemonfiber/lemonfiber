//! Which volumes nobody named held files that are not in what their service uses now: a start
//! says it once, and one at boot says it to nobody.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::Ctx;
use crate::app::project::told;
use crate::instant::Instant;
use crate::model::Outside;

/// The name this check and anything answering it share.
pub(crate) const CHECK: &str = "storage.volumes-kept-apart";

/// The heading an operator reads this under.
const TITLE: &str = "Docker volumes without a name that a service used before";

/// Names each volume that held files its service does not use, for as long as it is there.
pub(crate) struct KeptApartCheck {
    /// The machine asked.
    ctx: Ctx,
}

impl KeptApartCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for KeptApartCheck {
    fn category(&self) -> Category {
        Category::Storage
    }

    async fn run(&self) -> Vec<Finding> {
        found(&self.ctx).await
    }
}

/// What is found of the volumes files were left in on the machine `ctx` is.
async fn found(ctx: &Ctx) -> Vec<Finding> {
    let verdict = match told(ctx).await {
        Ok(told) if told.is_empty() => return Vec::new(),
        Ok(told) => Verdict::Pass {
            note: Some(told.iter().map(said).collect::<Vec<_>>().join(" ")),
        },
        Err(why) => Verdict::Skipped {
            reason: format!("which volumes those are could not be read: {why}"),
        },
    };
    vec![Finding::in_category(
        Category::Storage,
        CHECK,
        TITLE,
        verdict,
    )]
}

/// What is said of `one`, looked into at `looked`.
fn said((one, looked): &(Outside, Instant)) -> String {
    format!(
        "The Docker volume {} that {} used had files in it when lemonfiber looked on {}. {} uses \
         {} now, and they were not copied there. To copy out what is in the volume: {}. Only \
         once you have checked that you have everything, this removes that one volume: {}.",
        one.volume,
        one.service,
        looked
            .day()
            .map_or_else(|| looked.said(), |day| day.to_string()),
        one.service,
        one.to,
        one.copying(),
        one.clearing()
    )
}

#[cfg(test)]
mod tests;
