//! Holding the household back while the disk has no room, and letting it go again.
//!
//! [`notices`](super::notices) puts the sentence where the house will read it; this stops
//! the thing the sentence is about. They go up and come down on the one reading, which is
//! the whole of why the block is not a silent one. A request service offers no way to
//! refuse in words of somebody else's choosing — what it offers is a permission, and a
//! permission taken away is a button that is simply gone. Beside a heading at the top of
//! the page saying the disk has no room and that this is nobody's limit, that same missing
//! button is a refusal with a reason.
//!
//! **Not through a quota, deliberately.** The requirement is that a full disk refuses in
//! the disk's own words and never as somebody's allowance, and the service keeps the two
//! apart in its own sentences: `Movie Quota exceeded.` for one, `You do not have
//! permission to make movie requests.` for the other. Reaching for the quota to stop the
//! asking would put the disk's refusal into the words of a limit and send a household off
//! to raise one — the one move that cannot help.
//!
//! **What is taken is written down first, because giving it back is not a grant.** What a
//! household may ask for is the operator's to decide and not this program's, so what goes
//! back is the number that came off and nothing else: a member who could only ask for the
//! higher quality gets that. It is read and written down before anything is taken, so a call
//! that was carried out and never answered leaves nobody held back with nothing to say so;
//! and where it cannot be read or written down, nothing is taken. Somebody who may ask for
//! anything as it would go back is left as they are, since nothing was taken from them, or
//! the operator has decided since.
//!
//! **It lets go on the reading it holds on, and on no other.** This program has no clock;
//! the sweeps it does happen on the way past a command somebody typed. A house whose disk
//! fills and empties again while nobody reads the household stays held back until somebody
//! does — the same cadence the notice beside it already runs on, and the reason the two are
//! written in one pass rather than two.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::request::intake;

use crate::app::{record, targets, Ctx};
use crate::error::codes::quota::{UNREACHABLE, UNRECORDED};
use crate::error::household::Obstacle;
use crate::ports::service::{Approving, Holding};

use crate::config::paths::HELD_BACK as NAME;

/// Who has had their asking taken away, and what came off each of them.
///
/// Keyed by the request service's own identifier, because that is what gives it back.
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

/// Hold the household back or let it go, according to where the disk stands.
///
/// Answers with what went wrong rather than failing, for the reason the notice beside it
/// does: this rides along on a reading, and a household list that refused to be read
/// because a permission would not be written would report nothing about anybody.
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

/// Write `now` down in place of `was`, and say so with `unkept` where that failed.
///
/// Written only where it changed. This runs on every reading of the household, and a file
/// rewritten on every glance is one a backup and a watcher both see move for nothing.
fn kept(ctx: &Ctx, was: &HeldBack, now: &HeldBack, unkept: &'static str) -> Option<Obstacle> {
    if now == was {
        return None;
    }
    record::keep(targets::beside_env(ctx, NAME).as_deref(), now)
        .err()
        .map(|_| Obstacle::new(UNRECORDED, unkept))
}

/// Hold back the media server's `members`, just linked, where the disk has no room.
///
/// An account a link makes may ask from the moment it is made, so one made while the
/// household is held back is held back with it, and written down to be let go with it.
/// One that could not be is left to the next reading of the household, which holds it
/// back or says why it could not.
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

/// Take the asking from everybody who still has it, what each may ask for written down first.
///
/// Merged into what is already written down: this runs again on every reading while the disk
/// stays full, and the second run finds nothing left to take from anybody the first took
/// from. What somebody may ask for now takes the place of an older line about them, since the
/// operator has decided it since.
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
            // Nothing to take is nobody held back: an owner, whose permissions this
            // service reads past anyway, and somebody already held back on an earlier
            // reading, whose line stays as it is.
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

/// Give everybody back exactly what was taken, and forget those who got it and those who may
/// ask for something as it is.
///
/// Whoever the service would not answer for keeps their line, so the next reading tries
/// again rather than leaving somebody unable to ask for good.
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
