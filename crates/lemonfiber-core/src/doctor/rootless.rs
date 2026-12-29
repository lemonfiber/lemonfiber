//! Whether the engine is a rootless one, which no stack is run on: asked by the doctor, by
//! setup before its first question, and by a start before it changes anything.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::error::codes::env::ENGINE_ROOTLESS;
use crate::error::Problem;
use crate::ports::docker::{Engine, Failure, Target};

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
    matches!(asked, Ok(Ok(Some(true)))).then(|| {
        Problem::declared(
            ENGINE_ROOTLESS,
            "This is a rootless Docker engine, and lemonfiber does not run a stack on one, so \
             nothing was started",
        )
    })
}

/// What the doctor says of a rootless engine, which asks nothing of it but what it is.
fn found() -> Problem {
    Problem::declared(
        ENGINE_ROOTLESS,
        "This is a rootless Docker engine, and lemonfiber does not run a stack on one: it starts \
         and restarts nothing here, and what runs already runs outside what it holds to",
    )
}

/// Asks the engine whether it is rootless.
pub(crate) struct RootlessCheck {
    /// The engine asked.
    engine: Arc<dyn Engine>,
    /// Which engine that is and whose configuration chose it, where this run is root's and the
    /// configuration somebody else's.
    chosen: Option<String>,
}

impl RootlessCheck {
    /// A check of `engine`, which `target` leads to.
    #[must_use]
    pub(crate) fn new(engine: Arc<dyn Engine>, target: &Target) -> Self {
        Self {
            engine,
            chosen: target.chosen_for_root(),
        }
    }
}

/// What asking an engine whether it is rootless came to, where it `said` this and was `chosen`
/// for root by somebody else's configuration.
fn verdict(said: Result<Option<bool>, Failure>, chosen: Option<&str>) -> Verdict {
    let beside = |reason: String| match chosen {
        Some(chosen) => format!("{reason}. {chosen}"),
        None => reason,
    };
    match said {
        Ok(Some(true)) => Verdict::Fail(match chosen {
            Some(chosen) => found().with_detail(chosen),
            None => found(),
        }),
        Ok(Some(false)) => Verdict::Pass {
            note: chosen.map(str::to_owned),
        },
        Ok(None) => Verdict::Skipped {
            reason: beside("the engine does not say whether it is rootless".to_owned()),
        },
        Err(why) => Verdict::Skipped {
            reason: beside(format!(
                "the engine could not be asked whether it is rootless: {why}"
            )),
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
            verdict(self.engine.rootless().await, self.chosen.as_deref()),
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
