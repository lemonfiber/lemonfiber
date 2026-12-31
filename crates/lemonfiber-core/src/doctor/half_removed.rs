//! Whether somebody was taken out of the household by halves.

use async_trait::async_trait;

use super::owed_right::OwedRightCheck;
use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::remove::unfinished::{told, unfinished};
use crate::app::{members, Ctx};
use crate::error::Remedy;
use crate::origin::Origin;

/// The name this check reports against, and what each person's finding begins with.
const CHECK: &str = "services.half-removed";

/// The heading an operator reads this under.
const TITLE: &str = "People taken out of the household by halves";

/// Whether a reset or a removal that was cut off left something undone.
pub(crate) fn cut_off(ctx: &Ctx) -> [Box<dyn Check>; 2] {
    [
        Box::new(OwedRightCheck::new(ctx.clone())),
        Box::new(HalfRemovedCheck { ctx: ctx.clone() }),
    ]
}

/// Names everybody whose removal was begun and not finished.
struct HalfRemovedCheck {
    /// The machine asked.
    ctx: Ctx,
}

#[async_trait]
impl Check for HalfRemovedCheck {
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

/// Each unfinished removal as a finding, by the name it is reported under, or that there is none.
async fn found(ctx: &Ctx) -> Vec<(String, Verdict)> {
    let whole = |verdict| vec![(CHECK.to_owned(), verdict)];
    match unfinished(ctx, &[]) {
        Err(problem) => {
            return whole(Verdict::Unverified {
                reason: format!(
                    "whether a removal was left unfinished is not known: {}",
                    problem.summary
                ),
                remedy: super::open_accounts::what_to_do(&problem),
            });
        }
        Ok(begun) if begun.is_empty() => return whole(nobody()),
        Ok(_) => {}
    }
    let household = match members::household(ctx).await {
        Some(server) => server.household().await.ok(),
        None => None,
    };
    let Some(household) = household else {
        return whole(Verdict::Unverified {
            reason: "a removal was begun, and the media server did not say whether it still holds \
                     their account"
                .to_owned(),
            remedy: Remedy::new("Check the media server is running")
                .with_detail("lemonfiber status"),
        });
    };
    let gone = unfinished(ctx, &household).unwrap_or_default();
    if gone.is_empty() {
        return whole(nobody());
    }
    gone.iter()
        .map(|one| {
            let check = format!("services.half-removed.{}", one.id);
            (check, Verdict::Warn(told(one, &household)))
        })
        .collect()
}

/// Said where no removal was left unfinished.
fn nobody() -> Verdict {
    Verdict::Pass {
        note: Some("no removal was left unfinished".to_owned()),
    }
}

#[cfg(test)]
mod tests;
