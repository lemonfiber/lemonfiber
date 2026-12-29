//! Which services reach the core from behind their fence: each the operator has not let,
//! each whose fence is not opened as it should be, and what a fence stays open to while the
//! core does not listen.

use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::error::codes::plugin::CORE_HELD_OFF;
use crate::error::{Problem, Remedy, State};
use crate::plugin::{grant_command, CORE};

/// The name this check and anything answering it share.
const CHECK: &str = "services.reaching-lemonfiber";

/// The heading an operator reads this under.
const TITLE: &str = "Services that reach lemonfiber from behind their fence";

/// One service that reaches the core from behind its fence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reaching {
    /// The plugin that brings it.
    pub(crate) plugin: String,
    /// The service.
    pub(crate) service: String,
    /// Whether the operator lets it.
    pub(crate) granted: bool,
    /// Whether its fence stands as another than the one written for what is let and where the
    /// core listens now: created before either changed.
    pub(crate) older: bool,
}

/// What the check reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Read {
    /// Each service that reaches the core from behind its fence.
    pub(crate) reaching: Vec<Reaching>,
    /// Where the core listens for them, or why no fence is opened to it.
    pub(crate) opening: Option<Result<String, String>>,
    /// Why the core does not answer them now, where it does not.
    pub(crate) silent: Option<String>,
}

/// Where what the check reads is read when it runs.
#[async_trait]
pub(crate) trait Reads: Send + Sync {
    /// What it reads now.
    ///
    /// # Errors
    ///
    /// Why what is installed cannot be read.
    async fn read(&self) -> Result<Read, String>;
}

/// Names each service held off the core, why, and what lets it through.
pub(crate) struct ReachingCheck {
    /// Where what it reads is read.
    reads: Arc<dyn Reads>,
}

impl ReachingCheck {
    /// A check over what `reads` answers when it runs.
    #[must_use]
    pub(crate) fn new(reads: Arc<dyn Reads>) -> Self {
        Self { reads }
    }
}

#[async_trait]
impl Check for ReachingCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            match self.reads.read().await {
                Ok(read) => verdict(&read),
                Err(why) => Verdict::Unverified {
                    reason: format!(
                        "which services reach lemonfiber from behind their fence is not known: \
                         {why}"
                    ),
                    remedy: Remedy::new(
                        "Read what is installed, which says why the record cannot be read",
                    )
                    .with_detail("lemonfiber plugin installed"),
                },
            },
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

/// Pass where each is let through and answered, or none reaches the core so; and a warning
/// saying each thing that holds one off, or leaves its fence open to what is not the core.
fn verdict(read: &Read) -> Verdict {
    if read.reaching.is_empty() {
        return Verdict::Pass { note: None };
    }
    let mut said = Vec::new();
    let mut remedies = Vec::new();
    let waiting: Vec<&Reaching> = read.reaching.iter().filter(|one| !one.granted).collect();
    let let_through = read.reaching.iter().any(|one| one.granted);
    if !waiting.is_empty() {
        said.push(format!(
            "{} not let through: behind a fence that refuses this machine until you approve it, \
             so what it tells or asks lemonfiber gets nowhere",
            services(&waiting)
        ));
        let mut plugins: Vec<&str> = waiting.iter().map(|one| one.plugin.as_str()).collect();
        plugins.dedup();
        remedies.push(
            Remedy::new("Let each plugin reach lemonfiber where you want it to").with_detail(
                plugins
                    .iter()
                    .map(|plugin| grant_command(plugin, CORE))
                    .collect::<Vec<_>>()
                    .join("; "),
            ),
        );
    }
    let older: Vec<&Reaching> = read.reaching.iter().filter(|one| one.older).collect();
    if !older.is_empty() {
        said.push(format!(
            "The fence of {} was created before what it lets through changed, so it may still \
             open a port lemonfiber no longer listens on, or none",
            services(&older)
        ));
        remedies.push(
            Remedy::new("Start the stack again, which creates that fence again")
                .with_detail("lemonfiber up"),
        );
    }
    if let_through {
        match (&read.opening, &read.silent) {
            (Some(Err(why)), _) => {
                said.push(format!("Every fence stays closed to lemonfiber: {why}"));
                remedies.push(listening());
            }
            (Some(Ok(at)), Some(why)) => {
                said.push(format!(
                    "lemonfiber does not answer them now: {why}. Their fences stay open to {at} \
                     of this machine all the same, whatever else may listen there"
                ));
                remedies.push(listening());
            }
            _ => {}
        }
    }
    let mut remedies = remedies.into_iter();
    let Some(first) = remedies.next() else {
        return Verdict::Pass {
            note: read
                .opening
                .as_ref()
                .and_then(|opening| opening.as_ref().ok())
                .map(|at| {
                    format!(
                        "{} reach lemonfiber at {at}, and nothing else of this machine",
                        services(&read.reaching.iter().collect::<Vec<_>>())
                    )
                }),
        };
    };
    let problem = Problem::new(
        CORE_HELD_OFF,
        "Not every service that reaches lemonfiber from behind its fence can, or its fence is \
         open where lemonfiber does not answer",
        format!("{}.", said.join(". ")),
        first,
    )
    .in_state(State::Guided);
    Verdict::Warn(remedies.fold(problem, Problem::or_try))
}

/// What has lemonfiber listen for the stack for as long as this machine runs.
fn listening() -> Remedy {
    Remedy::new("Have lemonfiber listen for them for as long as this machine runs")
        .with_detail(crate::listener::HOSTED)
}

/// Each of `reaching` with its plugin, as a sentence names it.
fn services(reaching: &[&Reaching]) -> String {
    reaching
        .iter()
        .map(|one| {
            format!(
                "{} (plugin {})",
                crate::text::plain(&one.service),
                crate::text::plain(&one.plugin)
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests;
