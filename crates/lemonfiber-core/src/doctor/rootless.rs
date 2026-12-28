//! Whether the engine is a rootless one, which no stack is run on: asked by the doctor, by
//! setup before its first question, and by a start before it changes anything.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::error::codes::env::ENGINE_ROOTLESS;
use crate::error::Problem;
use crate::ports::docker::{Engine, Failure};

/// The name this check and anything answering it share.
const CHECK: &str = "environment.rootless";

/// The heading an operator reads this under.
const TITLE: &str = "An engine that runs as root";

/// How long an engine is waited for before a start goes on without its answer.
const WITHIN: Duration = Duration::from_secs(5);

/// The refusal of a rootless `engine`; nothing where it is not one, does not say, or does
/// not answer within [`WITHIN`].
pub(crate) async fn refusal(engine: &dyn Engine) -> Option<Problem> {
    let asked = tokio::time::timeout(WITHIN, engine.rootless()).await;
    matches!(asked, Ok(Ok(Some(true)))).then(refused)
}

/// The problem of a rootless engine.
fn refused() -> Problem {
    Problem::declared(
        ENGINE_ROOTLESS,
        "This is a rootless Docker engine, and lemonfiber does not run a stack on one, so \
         nothing was started",
    )
}

/// Asks the engine whether it is rootless.
pub(crate) struct RootlessCheck {
    /// The engine asked.
    engine: Arc<dyn Engine>,
}

impl RootlessCheck {
    /// A check of `engine`.
    #[must_use]
    pub(crate) const fn new(engine: Arc<dyn Engine>) -> Self {
        Self { engine }
    }
}

/// What asking an engine whether it is rootless came to, where it `said` this.
fn verdict(said: Result<Option<bool>, Failure>) -> Verdict {
    match said {
        Ok(Some(true)) => Verdict::Fail(refused()),
        Ok(Some(false)) => Verdict::Pass { note: None },
        Ok(None) => Verdict::Skipped {
            reason: "the engine does not say whether it is rootless".to_owned(),
        },
        Err(why) => Verdict::Skipped {
            reason: format!("the engine could not be asked whether it is rootless: {why}"),
        },
    }
}

#[async_trait]
impl Check for RootlessCheck {
    fn category(&self) -> Category {
        Category::Environment
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Environment,
            CHECK,
            TITLE,
            verdict(self.engine.rootless().await),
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
