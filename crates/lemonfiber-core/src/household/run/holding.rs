//! Holding the household back while the disk has no room, and letting it go again.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::request::intake;

use crate::app::{record, targets, Ctx};
use crate::error::codes::quota::{UNREACHABLE, UNRECORDED};
use crate::error::household::Obstacle;
use crate::ports::service::{Approving, Holding};

use crate::config::paths::HELD_BACK as NAME;

/// What is noted as taken off each member, by the request service's own identifier.
type HeldBack = BTreeMap<String, u64>;

/// What is said where the service would not take the household's asking away.
const STILL_ASKING: &str = "the request service would not stop the household asking while \
                            the disk has no room, so something may still be asked for that \
                            cannot be fetched — read the household again once it answers";

/// What is said where the service would not give it back.
const STILL_HELD: &str = "the request service would not give the household back what it \
                          may ask for now that there is room, so somebody may still find \
                          they cannot ask — read the household again once it answers";

/// What is said where what is about to be taken could not be written down beside the settings.
const NOT_WRITTEN_DOWN: &str = "what the household may ask for could not be written down \
                                beside the settings, so nobody was held back while the disk \
                                has no room, and something may still be asked for that \
                                cannot be fetched — check that lemonfiber can write there";

/// What is said where who was let go could not be written down beside the settings.
const NOT_FORGOTTEN: &str = "who the disk is holding back could not be written down beside \
                             the settings, so the next reading will work from an older \
                             answer — check that lemonfiber can write there";

/// Hold the household back or let it go, according to where the disk stands, and say what
/// went wrong.
pub(super) async fn as_the_disk_stands(
    ctx: &Ctx,
    requests: &dyn Approving,
    members: &[&str],
    no_room: bool,
    dry_run: bool,
) -> Vec<Obstacle> {
    if dry_run {
        return Vec::new();
    }
    let was: HeldBack = record::beside(ctx, NAME);
    if no_room {
        taking_away(ctx, requests, members, was).await
    } else {
        giving_back(ctx, requests, was).await
    }
}

/// Write `now` down where it differs from `was`, and say so with `unkept` where that failed.
fn kept(ctx: &Ctx, was: &HeldBack, now: &HeldBack, unkept: &'static str) -> Option<Obstacle> {
    if now == was {
        return None;
    }
    record::keep(targets::beside_env(ctx, NAME).as_deref(), now)
        .err()
        .map(|_| Obstacle::new(UNRECORDED, unkept))
}

/// Hold back the media server's `members`, just linked, where the disk has no room.
pub(crate) async fn once_linked(ctx: &Ctx, requests: &dyn intake::Fills, members: &[String]) {
    if crate::space::run::admits(ctx).await.is_ok() {
        return;
    }
    let mut linked = Vec::new();
    for member in members {
        if let Ok(Some(held)) = requests.requesting(member).await {
            linked.push(held.id);
        }
    }
    let linked: Vec<&str> = linked.iter().map(String::as_str).collect();
    let _ = as_the_disk_stands(ctx, requests, &linked, true, ctx.dry_run).await;
}

/// Take the asking from each of `members` who still has it, what each may ask for written down
/// first and added to `was`.
async fn taking_away(
    ctx: &Ctx,
    requests: &dyn Approving,
    members: &[&str],
    was: HeldBack,
) -> Vec<Obstacle> {
    let mut said = Vec::new();
    let mut held = was.clone();
    let mut asking = Vec::new();
    for member in members {
        match requests.may_ask(member).await {
            Ok(may) if may.anything() => {
                held.insert((*member).to_owned(), may.taken);
                asking.push(*member);
            }
            Ok(_) => {}
            Err(_) => said.push(Obstacle::new(UNREACHABLE, STILL_ASKING)),
        }
    }
    if let Some(unkept) = kept(ctx, &was, &held, NOT_WRITTEN_DOWN) {
        said.dedup();
        said.push(unkept);
        return said;
    }
    let mut taken = held.clone();
    for member in asking {
        match requests.hold_requests(member).await {
            Ok(came_off) if came_off.anything() => {
                taken.insert(member.to_owned(), came_off.taken);
            }
            Ok(_) => {}
            Err(_) => said.push(Obstacle::new(UNREACHABLE, STILL_ASKING)),
        }
    }
    said.dedup();
    said.extend(kept(ctx, &held, &taken, NOT_FORGOTTEN));
    said
}

/// Give everybody in `was` who may ask for nothing back exactly what was taken, and forget
/// all but those the request service did not answer for.
async fn giving_back(ctx: &Ctx, requests: &dyn Approving, was: HeldBack) -> Vec<Obstacle> {
    let mut still = HeldBack::new();
    let mut said = Vec::new();
    for (member, taken) in &was {
        let given = match requests.may_ask(member).await {
            Ok(may) if may.anything() => Ok(()),
            Ok(_) => {
                requests
                    .release_requests(member, Holding { taken: *taken })
                    .await
            }
            Err(failure) => Err(failure),
        };
        if given.is_err() {
            still.insert(member.clone(), *taken);
            said.push(Obstacle::new(UNREACHABLE, STILL_HELD));
        }
    }
    said.dedup();
    said.extend(kept(ctx, &was, &still, NOT_FORGOTTEN));
    said
}

#[cfg(test)]
mod tests;
