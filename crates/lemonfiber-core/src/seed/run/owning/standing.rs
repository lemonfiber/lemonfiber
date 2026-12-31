//! Who owns each part the household reaches that belongs to whoever comes to it first, as
//! the record and the part itself say.

use std::collections::BTreeSet;
use std::time::Duration;

use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_manifest::Manifest;

use super::opening::{first_come, unopened, unspoken};
use super::reached::Seen;
use super::{ours, Ctx};
use crate::model::{Ownerless, Unowned};
use crate::plugin::Installed;
use crate::ports::service::{Failure, Owner, Ownership};
use crate::seed::{State, Wiring};
use crate::wiring::Filler;

/// How long a part has to say who owns it before it is taken as silent.
const ANSWERED_WITHIN: Duration = Duration::from_secs(5);

/// What a part answers of who owns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Said {
    /// Whether it has an owner, where it says so.
    owned: Option<bool>,
    /// Whether it takes what lemonfiber holds for it, where it answers that.
    ours: Option<bool>,
}

impl Said {
    /// A part that answers nothing.
    const NOTHING: Self = Self {
        owned: None,
        ours: None,
    };
}

/// Which parts are asked who owns them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asking {
    /// Every one.
    Every,
    /// Each but one claimed over `owner.claim`, which is named only while it is closed.
    BesideTheClaimed,
}

/// Each part of `manifest`'s and `installed`'s that belongs to whoever comes to it first and that
/// lemonfiber does not hold for certain, as `asking` asks them, reached by the household or not:
/// those `running` alone, where what runs is given. Beside them each `running` one of the stack's
/// own that is closed since nothing records who holds it.
pub(crate) async fn unowned(
    ctx: &Ctx,
    (manifest, installed): (&Manifest, &[Installed]),
    running: Option<&BTreeSet<String>>,
    asking: Asking,
) -> Vec<Unowned> {
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let (baseline, _) = super::super::load_baseline(ctx).starting();
    let theirs = super::super::unmanaged(ctx, manifest, installed);
    let closed = unopened(&fillers, (&manifest.services, installed), &baseline);
    let elsewhere = super::elsewhere(ctx);
    let reached = still_reached(ctx, (&closed, &theirs), running).await;
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let asked = first_come(&fillers)
        .filter(|(part, _)| running.is_none_or(|running| running.contains(&part.id)))
        .filter(|(part, _)| seen.insert(&part.id))
        .map(|(part, speaker)| {
            let unmanaged = theirs.contains(&part.id);
            let recorded = ours(&baseline, &part.id, speaker.installed_at);
            let shut = closed.contains(&part.id) && !unmanaged;
            let still = reached.contains(&part.id);
            let disputed = elsewhere(&part.id);
            async move {
                let standing = if shut && still {
                    Some(Ownerless::Reachable)
                } else if shut && disputed {
                    Some(Ownerless::Elsewhere)
                } else if shut {
                    Some(Ownerless::Closed)
                } else if asking == Asking::BesideTheClaimed && claimed(speaker) {
                    None
                } else {
                    let said = said_in_time(ctx, speaker).await;
                    match standing(said, (unmanaged, recorded)) {
                        Some(Ownerless::Refused) if claimed(speaker) => Some(Ownerless::SignedOut),
                        other => other,
                    }
                };
                standing.map(|standing| Unowned::of(&part.id, &part.name, standing))
            }
        })
        .collect::<Vec<_>>();
    let own = unspoken(&fillers, (&manifest.services, installed), &baseline)
        .into_iter()
        .filter(|service| running.is_some_and(|running| running.contains(&service.id)))
        .filter(|service| !theirs.contains(&service.id))
        .map(|service| {
            let standing = if reached.contains(&service.id) {
                Ownerless::Reachable
            } else {
                Ownerless::Unrecorded
            };
            Unowned::of(&service.id, &service.name, standing)
        });
    let asked = futures_util::future::join_all(asked).await;
    asked.into_iter().flatten().chain(own).collect()
}

/// Each of `closed` that is `running` and none of `theirs`, that the household may reach all the
/// same: every one of them where that is not said in time.
async fn still_reached(
    ctx: &Ctx,
    (closed, theirs): (&BTreeSet<String>, &BTreeSet<String>),
    running: Option<&BTreeSet<String>>,
) -> BTreeSet<String> {
    let standing: BTreeSet<String> = closed
        .difference(theirs)
        .filter(|id| running.is_some_and(|running| running.contains(*id)))
        .cloned()
        .collect();
    if standing.is_empty() {
        return standing;
    }
    let reading = async {
        let seen = Seen::now(ctx).await?;
        Some(seen.still_reached(ctx, &standing).await)
    };
    let read = tokio::time::timeout(ANSWERED_WITHIN, reading).await;
    read.unwrap_or(Some(standing)).unwrap_or_default()
}

/// [`unowned`] for the stack as it stands now: none where what is here or what runs cannot
/// be read.
pub(crate) async fn unowned_here(ctx: &Ctx, asking: Asking) -> Vec<Unowned> {
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return Vec::new();
    };
    let Ok(register) = crate::app::plugins::read(ctx) else {
        return Vec::new();
    };
    let running = crate::app::engine::Containers::read(ctx).await.living();
    unowned(
        ctx,
        (&manifest, register.installed()),
        Some(&running),
        asking,
    )
    .await
}

/// The services lemonfiber does not hold for certain on this machine, read each time they are
/// asked after.
pub(crate) struct Standings(Ctx);

impl Standings {
    /// Those of the stack `ctx` reads.
    pub(crate) fn of(ctx: &Ctx) -> Self {
        Self(ctx.clone())
    }
}

#[async_trait::async_trait]
impl crate::doctor::unowned::Stands for Standings {
    async fn unowned(&self) -> Vec<Unowned> {
        unowned_here(&self.0, Asking::BesideTheClaimed).await
    }
}

/// Each part that would be left to the operator once `declared` is unmanaged, that is not
/// theirs yet and that nobody is known to own.
pub(crate) async fn left_to_the_operator(
    ctx: &Ctx,
    declared: Vec<(String, String)>,
) -> Vec<Unowned> {
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return Vec::new();
    };
    let register = crate::app::plugins::read_or_empty(ctx);
    let already = super::super::unmanaged(ctx, &manifest, register.installed());
    let mut after = ctx.clone();
    after.settings.unmanaged = declared;
    unowned(
        &after,
        (&manifest, register.installed()),
        None,
        Asking::Every,
    )
    .await
    .into_iter()
    .filter(|one| matches!(one.standing, Ownerless::Nobodys | Ownerless::Unguarded))
    .filter(|one| !already.contains(&one.service))
    .collect()
}

/// Each request service the operator leaves to lemonfiber that it does not hold for certain
/// once a seed is done, as the seed reports it: nothing on a rehearsal.
pub(crate) async fn unsure(ctx: &Ctx) -> Vec<Wiring> {
    if ctx.dry_run {
        return Vec::new();
    }
    unowned_here(ctx, Asking::BesideTheClaimed)
        .await
        .into_iter()
        .filter_map(|one| {
            let state = match one.standing {
                Ownerless::Nobodys | Ownerless::Unguarded => return None,
                Ownerless::Refused | Ownerless::Elsewhere | Ownerless::SignedOut => {
                    State::Refused { reason: one.why }
                }
                Ownerless::Reachable => State::Failed { detail: one.why },
                Ownerless::Closed | Ownerless::Unrecorded | Ownerless::Lost | Ownerless::Silent => {
                    State::Skipped { reason: one.why }
                }
            };
            Some(Wiring::settled(
                format!("{} held by lemonfiber", one.name),
                state,
            ))
        })
        .collect()
}

/// Whether `speaker` claims the part it stands in front of.
fn claimed(speaker: &Filler) -> bool {
    speaker.contracted(claim::CAPABILITY, claim::MAJOR)
}

/// How a part open to the household stands, having `said` who owns it: nothing where
/// lemonfiber holds it, or where it is `unmanaged` and somebody owns it, by its own word or
/// as `recorded` when lemonfiber came to hold it.
const fn standing(said: Said, (unmanaged, recorded): (bool, bool)) -> Option<Ownerless> {
    match (said.owned, said.ours, unmanaged) {
        (Some(false), _, true) => Some(Ownerless::Nobodys),
        (Some(false), _, false) => Some(Ownerless::Lost),
        (_, Some(true), _) | (Some(true), _, true) => None,
        (None, _, true) if recorded => None,
        (None, _, true) => Some(Ownerless::Unguarded),
        (_, Some(false), false) => Some(Ownerless::Refused),
        (_, None, false) => Some(Ownerless::Silent),
    }
}

/// Whether the part behind `speaker` says itself, within the time it has, that nobody owns it.
pub(super) async fn nobodys(ctx: &Ctx, speaker: &Filler) -> bool {
    let asking = async {
        if claimed(speaker) {
            let asked = super::asked(ctx, speaker).await?;
            return Some(matches!(asked.owner().await, Ok(Owner::Open)));
        }
        let requests = crate::app::targets::requests_as_owner(ctx, speaker).await?;
        Some(matches!(requests.owned().await, Ok(false)))
    };
    let said = tokio::time::timeout(ANSWERED_WITHIN, asking).await;
    matches!(said, Ok(Some(true)))
}

/// What the part behind `speaker` says within the time it has.
async fn said_in_time(ctx: &Ctx, speaker: &Filler) -> Said {
    tokio::time::timeout(ANSWERED_WITHIN, said(ctx, speaker))
        .await
        .unwrap_or(Said::NOTHING)
}

/// What the part behind `speaker` says of who owns it.
async fn said(ctx: &Ctx, speaker: &Filler) -> Said {
    if claimed(speaker) {
        let Some(asked) = super::asked(ctx, speaker).await else {
            return Said::NOTHING;
        };
        return match asked.owner().await {
            Ok(Owner::Ours) => Said {
                owned: Some(true),
                ours: Some(true),
            },
            Ok(Owner::Theirs) => Said {
                owned: Some(true),
                ours: Some(false),
            },
            Ok(Owner::Open) => Said {
                owned: Some(false),
                ours: None,
            },
            Ok(Owner::Settling) | Err(_) => Said::NOTHING,
        };
    }
    let Some(requests) = crate::app::targets::requests_as_owner(ctx, speaker).await else {
        return Said::NOTHING;
    };
    let owned = requests.owned().await.ok();
    let ours = match owned {
        Some(false) => None,
        _ => match requests.answers().await {
            Ok(()) => Some(true),
            Err(Failure::Unauthorised { .. }) => Some(false),
            Err(_) => None,
        },
    };
    Said { owned, ours }
}
