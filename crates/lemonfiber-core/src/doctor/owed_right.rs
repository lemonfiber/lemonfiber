//! Whether a reset that was cut off left somebody without the right to administer the media server.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::accesses::{OnRecord, on_record};
use crate::app::{Ctx, members};
use crate::error::codes::open::RIGHT_OWED;
use crate::error::{Problem, Remedy};
use crate::instant::Instant;
use crate::origin::Origin;
use crate::ports::service::Member;

/// The name this check reports against, and what each account's finding begins with.
const CHECK: &str = "services.owed-right";

/// The heading an operator reads this under.
const TITLE: &str = "Administrators a reset left without their right";

/// Names every account that is owed the right to administer the media server and does not have
/// it.
pub(crate) struct OwedRightCheck {
    /// The machine asked.
    ctx: Ctx,
}

impl OwedRightCheck {
    /// A check of the household `ctx` holds.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for OwedRightCheck {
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
        let found = found(&self.ctx).await;
        found
            .into_iter()
            .map(|(check, verdict)| {
                Finding::in_category(Category::Services, &check, TITLE, verdict)
            })
            .collect()
    }
}

/// Each account that is without the right it is owed, as findings, each by the name it is
/// reported under, or that there is none.
async fn found(ctx: &Ctx) -> Vec<(String, Verdict)> {
    let whole = |verdict| vec![(CHECK.to_owned(), verdict)];
    let held = match on_record(ctx) {
        OnRecord::Read(held) => held,
        OnRecord::Missing => return whole(nobody()),
        OnRecord::Unreadable(problem) => {
            return whole(Verdict::Unverified {
                reason: format!(
                    "whether a reset left anybody without that right is not known: {}",
                    problem.summary
                ),
                remedy: super::open_accounts::what_to_do(&problem),
            });
        }
    };
    if held.accounts.values().all(|access| access.owed.is_none()) {
        return whole(nobody());
    }
    let household = match members::household(ctx).await {
        Some(server) => server.household().await.ok(),
        None => None,
    };
    let Some(household) = household else {
        return whole(Verdict::Unverified {
            reason: "a reset of an administrator was cut off, and the media server did not say \
                     whether they have that right"
                .to_owned(),
            remedy: Remedy::new("Check the media server is running")
                .with_detail("lemonfiber status"),
        });
    };
    let without: Vec<(String, Verdict)> = household
        .iter()
        .filter(|account| !account.access.administrator)
        .filter_map(|account| {
            let since = held.accounts.get(&account.id)?.owed?;
            let check = format!("services.owed-right.{}", account.id);
            Some((check, Verdict::Warn(owed(account, since))))
        })
        .collect();
    if without.is_empty() {
        return whole(nobody());
    }
    without
}

/// Said where nobody is without a right they are owed.
fn nobody() -> Verdict {
    Verdict::Pass {
        note: Some("no reset left anybody without it".to_owned()),
    }
}

/// What the operator is told of `account`, owed the right since `since`: also whether it is
/// switched off right now.
fn owed(account: &Member, since: Instant) -> Problem {
    let name = &account.name;
    let stands = if account.access.disabled {
        "The account is switched off until then"
    } else {
        "The account is on, so somebody may still be able to sign in to it until then"
    };
    Problem::new(
        RIGHT_OWED,
        format!(
            "{name} has been without the right to administer the media server since {}",
            since.said()
        ),
        format!(
            "A reset takes that right for a moment, and one was cut off before it gave it back. \
             {stands}. Where somebody took it away on purpose since, take it away again afterwards."
        ),
        Remedy::new("Finish that reset, which gives it back and shows a new password once")
            .with_detail(crate::commands::reissue(name)),
    )
}

#[cfg(test)]
mod tests;
