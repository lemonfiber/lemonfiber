use std::sync::Mutex;

use async_trait::async_trait;

use super::{KIND, MemberCall, check};
use crate::alert::{Digest, Outbox};
use crate::app::conditions::load;
use crate::app::fixtures::{ctx_at, scratch};
use crate::error::codes::play::{DOOR_UNREADY, MISNAMED};
use crate::health::Reach;
use crate::notify::run::notify;
use crate::notify::{Channel, Undelivered};

/// A member's call of `operation`, meeting the fault `met` names, put into the conditions.
fn observed(ctx: &crate::app::Ctx, operation: &str, met: Option<crate::error::Code>) {
    MemberCall { operation, met }.observed(ctx);
}

/// The operation the cases are a member's calls of.
const TITLE: &str = "GET /api/held/{id}";

/// Another operation, called beside it.
const PICTURE: &str = "GET /api/held/{id}/poster";

/// A channel that keeps every digest it is handed.
#[derive(Default)]
struct Kept(Mutex<Vec<Digest>>);

impl Kept {
    fn digests(&self) -> Vec<Digest> {
        self.0.lock().map(|kept| kept.clone()).unwrap_or_default()
    }
}

#[async_trait]
impl Channel for Kept {
    fn name(&self) -> &'static str {
        "kept"
    }

    async fn deliver(&self, digest: &Digest) -> Result<(), Undelivered> {
        if let Ok(mut kept) = self.0.lock() {
            kept.push(digest.clone());
        }
        Ok(())
    }
}

/// Whether the condition for `operation` stands in `ctx`'s store.
fn standing(ctx: &crate::app::Ctx, operation: &str) -> bool {
    load(ctx)
        .get(&check(operation))
        .is_some_and(|condition| condition.cleared.is_none())
}

#[tokio::test]
async fn a_fault_a_member_meets_again_and_again_is_told_to_the_operator_once() {
    let ctx = ctx_at("member-fault-once");
    let kept = Kept::default();
    let mut outbox = Outbox::default();

    for _ in 0..3 {
        observed(&ctx, TITLE, Some(DOOR_UNREADY));
        let mut conditions = load(&ctx);
        notify(&ctx, Reach::Running, &mut conditions, &mut outbox, &[&kept]).await;
    }

    let told: Vec<(String, String)> = kept
        .digests()
        .iter()
        .flat_map(|digest| digest.alerts.iter())
        .map(|alert| (alert.kind.clone(), alert.summary.clone()))
        .collect();
    assert_eq!(
        told,
        vec![(
            KIND.to_owned(),
            format!("A household member's {TITLE} failed with {DOOR_UNREADY}")
        )]
    );
}

#[test]
fn a_members_next_call_of_the_operation_that_succeeds_clears_it() {
    let ctx = ctx_at("member-fault-cleared");
    observed(&ctx, TITLE, Some(DOOR_UNREADY));
    assert!(standing(&ctx, TITLE));

    observed(&ctx, TITLE, None);

    assert!(!standing(&ctx, TITLE));
}

#[test]
fn a_call_of_another_operation_that_succeeds_leaves_it_standing() {
    let ctx = ctx_at("member-fault-elsewhere");
    observed(&ctx, TITLE, Some(DOOR_UNREADY));

    observed(&ctx, PICTURE, None);

    assert!(standing(&ctx, TITLE));
    assert!(load(&ctx).get(&check(PICTURE)).is_none());
}

#[test]
fn a_fault_met_under_another_code_is_the_same_condition_holding_the_newer_code() {
    let ctx = ctx_at("member-fault-recoded");
    observed(&ctx, TITLE, Some(DOOR_UNREADY));

    observed(&ctx, TITLE, Some(MISNAMED));

    let conditions = load(&ctx);
    let held: Vec<(&str, &str)> = conditions
        .raised()
        .iter()
        .map(|condition| (condition.check.as_str(), condition.summary.as_str()))
        .collect();
    let summary = format!("A household member's {TITLE} failed with {MISNAMED}");
    assert_eq!(held, vec![(check(TITLE).as_str(), summary.as_str())]);
}

#[test]
fn a_call_that_succeeds_with_nothing_standing_writes_nothing() {
    let ctx = ctx_at("member-fault-untouched");

    observed(&ctx, TITLE, None);

    assert!(
        !scratch("member-fault-untouched")
            .join(crate::config::paths::CONDITIONS)
            .exists()
    );
}

#[test]
fn a_rehearsal_raises_nothing() {
    let ctx = crate::app::Ctx {
        dry_run: true,
        ..ctx_at("member-fault-rehearsed")
    };

    observed(&ctx, TITLE, Some(DOOR_UNREADY));

    assert!(load(&ctx).is_empty());
}
