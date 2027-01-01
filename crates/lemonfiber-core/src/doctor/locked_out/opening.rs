//! Opening an account that was left closed, and starting the service that opens them.

use std::time::Duration;

use super::{Locked, LockedOutCheck, Wrong, recorded, wording};
use crate::commands::reissue;
use crate::household::locked::{Asked, named, same_account};
use crate::patience::{Patience, RESTART};
use crate::ports::service::{LockStanding, LockedOut, LockedOuts};
use crate::repair::{Attempt, Repair};

/// How long the decline service is given to see that an account was opened: it looks every ten
/// seconds.
const SEEN: Patience = Patience {
    between: Duration::from_secs(3),
    asks: 10,
};

/// Carrying out `repair`.
pub(super) async fn mended(check: &LockedOutCheck, repair: &Repair) -> Attempt {
    let wrong = check
        .found()
        .find(|wrong| wording::offered(wrong).check == repair.check);
    match (&check.asked, wrong) {
        (Some(locked), Some(Wrong::Silent)) => started_again(locked).await,
        (Some(locked), Some(Wrong::LeftClosed(lock))) => opened(locked, lock).await,
        _ => stopped("nothing this check found answers to that repair, so nothing was changed"),
    }
}

/// A repair that stopped with `leaving`.
fn stopped(leaving: impl Into<String>) -> Attempt {
    Attempt::Stopped {
        leaving: leaving.into(),
    }
}

/// The decline service started again, and answering.
async fn started_again(locked: &Locked) -> Attempt {
    if let Err(why) = locked.service.started_again().await {
        return stopped(format!(
            "the decline service did not start, so somebody who is locked out may stay so. \
             lemonfiber reissue <name> gives them a new way in: {why}"
        ));
    }
    let answered = RESTART
        .until(
            || recorded(locked),
            |asked: &Asked| *asked != Asked::Unanswered,
        )
        .await;
    if answered == Asked::Unanswered {
        return stopped(
            "the decline service was started again and does not answer yet, so somebody who is \
             locked out may stay so. lemonfiber reissue <name> gives them a new way in",
        );
    }
    Attempt::carried()
}

/// The account `found` is on opened again, where the service's record still says it is held.
///
/// The record is read again first, because between looking and acting the service may have let
/// the account in, or seen that somebody switched it off.
async fn opened(locked: &Locked, found: &LockedOut) -> Attempt {
    let name = named(found);
    let Some(household) = &locked.household else {
        return stopped(format!(
            "the media server could not be asked, so {name}'s account is still closed"
        ));
    };
    let Asked::Read(locks) = recorded(locked).await else {
        return stopped(format!(
            "the decline service no longer says what the lock on {name}'s account set aside, so \
             nothing was changed"
        ));
    };
    let Some(aside) = held_still(&locks, found).and_then(|lock| lock.aside.as_ref()) else {
        return stopped(format!(
            "the lock on {name}'s account changed since it was looked at, so nothing was \
             changed. Run the doctor again"
        ));
    };
    if let Err(failure) = household.unhold(&found.account, aside).await {
        return stopped(format!(
            "the media server did not open {name}'s account, so it may still be closed. {} gives \
             a new way in: {failure}",
            reissue(name)
        ));
    }
    let seen = SEEN
        .until(|| recorded(locked), |asked: &Asked| let_in(asked, found))
        .await;
    if let_in(&seen, found) {
        return Attempt::carried();
    }
    stopped(format!(
        "{name}'s account was opened at the media server, and the decline service has not seen \
         that yet"
    ))
}

/// The lock of `locks` that `found` is, where the account is held by it still.
fn held_still<'a>(locks: &'a LockedOuts, found: &LockedOut) -> Option<&'a LockedOut> {
    locks.locks.iter().find(|lock| {
        same_account(&lock.account, &found.account)
            && lock.until == found.until
            && lock.standing == LockStanding::Held
    })
}

/// Whether `asked` says that `found` holds its account no longer.
fn let_in(asked: &Asked, found: &LockedOut) -> bool {
    matches!(asked, Asked::Read(locks) if held_still(locks, found).is_none())
}
