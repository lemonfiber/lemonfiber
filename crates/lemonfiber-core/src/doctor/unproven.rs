//! Whether a secret lemonfiber replaced is not known yet to be taken by its service, or not
//! written yet everywhere it is read.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::Ctx;
use crate::error::Remedy;

/// The name this check and anything answering it share.
const CHECK: &str = "credentials.replaced";

/// The heading an operator reads this under.
const TITLE: &str = "Secrets replaced and not known to be taken";

/// Reports each secret replaced whose replacement did not get to its end.
pub(crate) struct UnprovenCheck {
    /// The machine whose store is read.
    ctx: Ctx,
}

impl UnprovenCheck {
    /// A check of the store on the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for UnprovenCheck {
    fn category(&self) -> Category {
        Category::Credentials
    }

    async fn run(&self) -> Vec<Finding> {
        let secrets = crate::settings::Stores::of(&self.ctx).secrets;
        secrets
            .unsettled()
            .iter()
            .map(|name| {
                let reason = if secrets.is_unwritten(name) {
                    format!(
                        "{name} was replaced, and the run that did so ended before the new value \
                         was written everywhere it is read"
                    )
                } else {
                    format!(
                        "{name} was replaced, and its service has not said since whether it \
                         takes the new value"
                    )
                };
                let remedy = Remedy::new("Seed again, which finishes it and asks the service")
                    .with_detail(format!("{} seed", crate::PRODUCT));
                Finding::in_category(
                    Category::Credentials,
                    CHECK,
                    TITLE,
                    Verdict::Unverified { reason, remedy },
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
