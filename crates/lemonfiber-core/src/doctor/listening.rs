//! Whether the stack's services reach the core: the listener asked from this machine by its
//! certificate, and its port from inside the network of each service that is given it.

use async_trait::async_trait;
use std::time::Duration;

use super::{Category, Check, Finding, Reported, Verdict, FILESYSTEM_BUDGET};
use crate::app::Ctx;
use crate::error::codes::serve::CORE_UNREACHED;
use crate::error::{Problem, Remedy};
use crate::fence::asking::Engine;
use crate::listener::{answers, opening, reached, reached_inside, Inside};
use crate::ports::docker::{Container, Lifecycle};

/// The name this check and anything answering it share.
const CHECK: &str = "services.core-reached";

/// The heading an operator reads this under.
const TITLE: &str = "Whether the stack's services reach lemonfiber";

/// Asks the listener, and each service given its address.
pub(crate) struct ListeningCheck {
    /// The machine asked.
    ctx: Ctx,
    /// The fence's image this build pins, where it pins one.
    image: Option<&'static str>,
    /// Each service given the listener's address, by its id.
    given: Vec<String>,
}

impl ListeningCheck {
    /// A check of the machine `ctx` is, whose services `given` are handed the listener's
    /// address, asked from inside their networks with `image`.
    #[must_use]
    pub(crate) fn new(ctx: Ctx, image: Option<&'static str>, mut given: Vec<String>) -> Self {
        given.sort_unstable();
        Self { ctx, image, given }
    }

    /// What asking came to.
    async fn verdict(&self) -> Verdict {
        if self.given.is_empty() {
            return Verdict::Skipped {
                reason: "no service tells lemonfiber what happened or draws its metrics".to_owned(),
            };
        }
        if let Err(why) = answers(&self.ctx).await {
            return Verdict::Warn(Problem::declared(CORE_UNREACHED, why));
        }
        let port = match reached(&self.ctx) {
            Ok((port, _)) => port,
            Err(why) => return Verdict::Warn(Problem::declared(CORE_UNREACHED, why)),
        };
        let Ok(containers) = self.ctx.seams.engine.list(&self.ctx.settings.project).await else {
            return unasked("the engine did not say where each service runs");
        };
        let running: Vec<(&String, &Container)> = self
            .given
            .iter()
            .filter_map(|service| {
                containers
                    .iter()
                    .find(|one| {
                        one.service == *service
                            && one.lifecycle == Lifecycle::Running
                            && !one.one_off
                    })
                    .map(|one| (service, one))
            })
            .collect();
        let asked = futures_util::future::join_all(running.iter().map(|(_, container)| {
            let engine = Engine {
                program: self.ctx.seams.program.as_ref(),
                fetching: None,
            };
            let namespace = container.inside.as_deref().unwrap_or(&container.id);
            reached_inside(engine, self.image, namespace, port)
        }))
        .await;
        let mut unreached = Vec::new();
        let mut not_known = Vec::new();
        for ((service, _), inside) in running.iter().zip(asked) {
            match inside {
                Inside::Reached => {}
                Inside::Unreached(why) => unreached.push(format!("{service} ({why})")),
                Inside::Unasked(why) => not_known.push(format!("{service} ({why})")),
            }
        }
        if !unreached.is_empty() {
            let closed = opening(&self.ctx)
                .err()
                .map(|why| format!(". No fence is opened to it: {why}"))
                .unwrap_or_default();
            return Verdict::Warn(Problem::declared(
                CORE_UNREACHED,
                format!(
                    "lemonfiber answers on port {port} of this machine, and these services do not \
                     reach it from inside their own networks: {}{closed}",
                    unreached.join("; ")
                ),
            ));
        }
        if !not_known.is_empty() {
            return unasked(&not_known.join("; "));
        }
        Verdict::Pass {
            note: Some(format!(
                "answered on port {port}, and reached from inside the network of each of these \
                 that runs: {}",
                self.given.join(", ")
            )),
        }
    }
}

/// The verdict where the listener answers and no service was asked whether it reaches it.
fn unasked(why: &str) -> Verdict {
    Verdict::Unverified {
        reason: format!(
            "lemonfiber answers the stack's services on this machine, and whether each reaches \
             it from inside its own network is not known: {why}"
        ),
        remedy: Remedy::new("Start the stack, then check again").with_detail("lemonfiber up"),
    }
}

#[async_trait]
impl Check for ListeningCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    fn budget(&self) -> Duration {
        FILESYSTEM_BUDGET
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
