//! Whether a key of the decline service's may still work at a media server the household left.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::invite::declining;
use crate::app::keys_handed::{by_hand, on_record, stands, Handed, Stands};
use crate::app::{targets, Ctx};
use crate::error::codes::decline::KEY_LEFT;
use crate::error::{Problem, Remedy};
use crate::origin::Origin;

/// The name this check reports against, and what each key's finding begins with.
const CHECK: &str = "services.decline-key-left";

/// The heading an operator reads this under.
const TITLE: &str = "Keys left at a media server the household moved away from";

/// How much of a key's SHA-256 tells one finding from another at the same server.
const TELLING: usize = 12;

/// Names every key of the decline service's that is not known to be gone from a media server it
/// does not act on any more.
pub(crate) struct KeyLeftCheck {
    /// The machine asked.
    ctx: Ctx,
    /// The stack it runs.
    manifest: lemonfiber_manifest::Manifest,
}

impl KeyLeftCheck {
    /// A check of the stack `manifest` on `ctx`.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx, manifest: lemonfiber_manifest::Manifest) -> Self {
        Self { ctx, manifest }
    }

    /// Each key left behind, as findings, each by the name it is reported under, or that there
    /// is none.
    async fn found(&self) -> Vec<(String, Verdict)> {
        let whole = |verdict| vec![(CHECK.to_owned(), verdict)];
        let handed = match on_record(&self.ctx) {
            Ok(handed) => handed,
            Err(problem) => {
                return whole(Verdict::Unverified {
                    reason: format!(
                        "whether a key was left at another media server is not known: {}",
                        problem.summary
                    ),
                    remedy: super::open_accounts::what_to_do(&problem),
                });
            }
        };
        let fillers = targets::fillers_here(&self.ctx, &self.manifest);
        let in_use = declining::service(&self.manifest.services)
            .and_then(|_| targets::declined_server(&fillers));
        let mut left = Vec::new();
        for one in handed {
            if in_use.as_ref().is_some_and(|now| now.id() == one.server) {
                continue;
            }
            if let Stands::Left(why) = stands(&self.ctx, &fillers, &one, in_use.as_ref()).await {
                left.push((reported_as(&one), Verdict::Warn(kept_there(&one, &why))));
            }
        }
        if left.is_empty() {
            return whole(Verdict::Pass {
                note: Some("no key is left at another one".to_owned()),
            });
        }
        left
    }
}

#[async_trait]
impl Check for KeyLeftCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    fn reports(&self) -> Option<Reported> {
        Some(Reported {
            check: CHECK.to_owned(),
            service: None,
            origin: Origin::Bundled,
        })
    }

    async fn run(&self) -> Vec<Finding> {
        let found = self.found().await;
        found
            .into_iter()
            .map(|(check, verdict)| {
                Finding::in_category(Category::Services, &check, TITLE, verdict)
            })
            .collect()
    }
}

/// The name the finding over `one` carries. Another key left at the same server later has
/// another, so an answer to this one is none to that.
fn reported_as(one: &Handed) -> String {
    let telling: String = one.hash.chars().take(TELLING).collect();
    format!("services.decline-key-left.{}.{telling}", one.server)
}

/// What the operator is told of `one`, left at its server as `why` says.
fn kept_there(one: &Handed, why: &str) -> Problem {
    let name = &one.name;
    Problem::new(
        KEY_LEFT,
        format!("The key the decline service had at {name} may still work there"),
        format!(
            "It was handed out on {}, and it administers the whole of {name} for whoever holds \
             it. The decline service does not use it any more, and it is not known to be gone: \
             {why}.",
            one.at.said()
        ),
        Remedy::new(format!(
            "Run this while {name} answers, which takes the key away"
        ))
        .with_detail("lemonfiber seed"),
    )
    .or_try(
        Remedy::new(format!("{}, then say that it is gone", by_hand(name)))
            .with_detail(format!("lemonfiber doctor --accept {}", reported_as(one))),
    )
}

#[cfg(test)]
mod tests;
