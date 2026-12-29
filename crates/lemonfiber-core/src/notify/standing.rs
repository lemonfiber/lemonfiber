//! Which members of the household are sent a notice now: those whose account stands at the
//! service holding the accounts, and is on.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::app::Ctx;
use crate::model::{Delivery, DeliveryOutcome};

/// How long one answer about the household is gone by, so that everything owed at once is
/// sent on one question.
pub(crate) const ANSWERS_FOR: Duration = Duration::from_secs(15);

/// Why a notice to a member waits.
pub(crate) const UNASKED: &str =
    "held: whether they are still in the household could not be asked of the media server";

/// Each member whose account stands and is on, or nothing where that could not be asked.
type Present = Option<Arc<BTreeSet<String>>>;

/// What becomes of a notice owed to somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Goes {
    /// It is sent.
    Out,
    /// It is dropped: they left the household, or their account is switched off.
    Nowhere,
    /// It is kept, whether they are still in the household not being known.
    Waits,
}

/// The household as it last answered, shared by every delivery of a run.
#[derive(Default)]
pub(crate) struct Standing {
    /// When it was asked, and what it answered.
    asked: Mutex<Option<(Instant, Present)>>,
}

impl Standing {
    /// What becomes of a notice owed to `member`; one owed to no member is sent.
    pub(crate) async fn of(&self, ctx: &Ctx, member: Option<&str>) -> Goes {
        let Some(member) = member else {
            return Goes::Out;
        };
        match self.present(ctx).await {
            None => Goes::Waits,
            Some(present) if present.contains(member) => Goes::Out,
            Some(_) => Goes::Nowhere,
        }
    }

    /// Each member whose account stands and is on, asked at most once in [`ANSWERS_FOR`].
    async fn present(&self, ctx: &Ctx) -> Present {
        let mut asked = self.asked.lock().await;
        if let Some((at, present)) = asked.as_ref() {
            if at.elapsed() < ANSWERS_FOR {
                return present.clone();
            }
        }
        let present = read(ctx).await;
        *asked = Some((Instant::now(), present.clone()));
        present
    }
}

/// Each member whose account stands and is on, as the household answers now.
async fn read(ctx: &Ctx) -> Present {
    let household = crate::app::admitting::opened(ctx).await?;
    let members = household.household().await.ok()?;
    let on = members.into_iter().filter(|one| !one.access.disabled);
    Some(Arc::new(on.map(|one| one.id).collect()))
}

/// Say among `failures`, at most `most` of them, that a notice waits at `now`, once for as
/// long as it goes on.
pub(crate) fn waiting(failures: &mut Vec<Delivery>, most: usize, now: u64) {
    let outcome = DeliveryOutcome::Failed(UNASKED.to_owned());
    if failures.first().is_some_and(|last| last.outcome == outcome) {
        return;
    }
    failures.insert(
        0,
        Delivery {
            at: now,
            kind: crate::alert::Notification::Ready,
            outcome,
        },
    );
    failures.truncate(most);
}

#[cfg(test)]
mod tests;
