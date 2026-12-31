//! Where the household is found at the moment somebody is checked against it.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

use crate::app::members::{self, Stands};
use crate::app::Ctx;
use crate::ports::service::Household;

/// How long a household opened once is asked again before it is opened afresh.
pub const KEPT_FOR: Duration = Duration::from_secs(10);

/// Where the household is found, at the moment somebody is checked against it.
#[async_trait::async_trait]
pub trait AtHand: Send + Sync {
    /// The household as it stands now, or nothing where there is none to ask.
    async fn now(&self, ctx: &Ctx) -> Option<Arc<dyn Household>>;

    /// How whoever holds account `id` now stands with the household, having just proved its
    /// password.
    async fn stands(&self, ctx: &Ctx, id: &str) -> Stands;
}

/// One household, the same at every asking, with everybody it signs in a member of it.
#[async_trait::async_trait]
impl AtHand for Arc<dyn Household> {
    async fn now(&self, _: &Ctx) -> Option<Arc<dyn Household>> {
        Some(Arc::clone(self))
    }

    async fn stands(&self, _: &Ctx, _: &str) -> Stands {
        Stands::In
    }
}

/// The household of the stack the context runs, opened from it at each asking.
pub struct Stacked;

#[async_trait::async_trait]
impl AtHand for Stacked {
    async fn now(&self, ctx: &Ctx) -> Option<Arc<dyn Household>> {
        members::household(ctx).await
    }

    async fn stands(&self, ctx: &Ctx, id: &str) -> Stands {
        members::stands(ctx, id).await
    }
}

/// A household opened from another and kept for [`KEPT_FOR`].
pub struct Remembered {
    asked: Arc<dyn AtHand>,
    held: Mutex<Option<(Instant, Arc<dyn Household>)>>,
}

impl Remembered {
    /// The household `asked` opens, kept for a few seconds at a time.
    #[must_use]
    pub fn over(asked: Arc<dyn AtHand>) -> Self {
        Self {
            asked,
            held: Mutex::new(None),
        }
    }

    fn kept(&self, asked: Instant) -> Option<Arc<dyn Household>> {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.as_ref()
            .filter(|(until, _)| asked < *until)
            .map(|(_, household)| Arc::clone(household))
    }
}

#[async_trait::async_trait]
impl AtHand for Remembered {
    async fn now(&self, ctx: &Ctx) -> Option<Arc<dyn Household>> {
        let asked = Instant::now();
        if let Some(kept) = self.kept(asked) {
            return Some(kept);
        }
        let opened = self.asked.now(ctx).await;
        *self.held.lock().unwrap_or_else(PoisonError::into_inner) = opened
            .as_ref()
            .map(|household| (asked + KEPT_FOR, Arc::clone(household)));
        opened
    }

    async fn stands(&self, ctx: &Ctx, id: &str) -> Stands {
        self.asked.stands(ctx, id).await
    }
}

/// The household `ctx` holds now, opened on a thread made for blocking.
///
/// None while whoever left it may be in the accounts a restore brought back still, so nobody
/// signs in on them meanwhile.
pub(super) async fn opened(ctx: &Ctx) -> Option<Arc<dyn Household>> {
    if crate::app::restore::household::stands(ctx) {
        return None;
    }
    let ctx = ctx.clone();
    tokio::task::spawn_blocking(move || {
        tokio::runtime::Handle::current().block_on(ctx.admitting.household.now(&ctx))
    })
    .await
    .ok()
    .flatten()
}

/// How account `id` stands with the household, asked on a thread made for blocking.
pub(super) async fn standing(ctx: &Ctx, id: &str) -> Stands {
    let (ctx, id) = (ctx.clone(), id.to_owned());
    tokio::task::spawn_blocking(move || {
        tokio::runtime::Handle::current().block_on(ctx.admitting.household.stands(&ctx, &id))
    })
    .await
    .unwrap_or(Stands::NotKnown)
}

/// The display name of account `id`, where the household holds it.
pub(super) async fn named(ctx: &Ctx, id: &str) -> Option<String> {
    let household = opened(ctx).await?;
    let members = household.household().await.ok()?;
    members
        .into_iter()
        .find(|member| member.id == id)
        .map(|member| member.name)
}
