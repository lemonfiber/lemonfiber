//! What the operator reads of each account that is locked, and of what would open it.

use super::{reported_as, Wrong, CHECK};
use crate::commands::reissue;
use crate::doctor::Verdict;
use crate::error::codes::lockout::{GUESSED_AT, LEFT_CLOSED, LOCKED, STAYS_CLOSED, UNLOOKED};
use crate::error::{Problem, Remedy};
use crate::household::locked::{named, same_account, Closed, Stands};
use crate::instant::Instant;
use crate::patience::RESTART;
use crate::ports::service::{LockStanding, LockUntold, LockedOut, LockedOuts, ASK_FOR_REPAIRS};
use crate::repair::Repair;

/// How many locks within a day are more than somebody mistyping.
const GUESSES: usize = 3;

/// A day, in seconds.
const DAY: u64 = 24 * 60 * 60;

/// The check does not apply, for this reason.
pub(super) fn skipped(reason: &str) -> Verdict {
    Verdict::Skipped {
        reason: reason.to_owned(),
    }
}

/// What one closed account is found as.
pub(super) fn verdict(one: &Closed<'_>) -> Verdict {
    let again =
        || Remedy::new("Give the person a new way in").with_detail(reissue(named(one.lock)));
    match one.stands {
        Stands::Held => Verdict::Warn(Problem::new(
            LOCKED,
            one.dated(),
            "It is let in again by itself. Whoever offered the wrong passwords was not let in",
            again(),
        )),
        Stands::LeftClosed => Verdict::Fail(Problem::new(
            LEFT_CLOSED,
            one.dated(),
            "Its person cannot sign in, not even with the right password",
            if one.lock.aside.is_some() {
                Remedy::new("Have lemonfiber open it").with_detail(ASK_FOR_REPAIRS)
            } else {
                again()
            },
        )),
        Stands::SwitchedOff => Verdict::Pass {
            note: Some(one.dated()),
        },
        Stands::NotTold(why) => Verdict::Warn(Problem::new(
            STAYS_CLOSED,
            one.dated(),
            "Somebody may have closed it on purpose, so lemonfiber does not open it",
            if matches!(why, LockUntold::Unrecorded | LockUntold::Unfinished) {
                again()
            } else {
                Remedy::new("Switch the account on at the media server if its person should get in")
            },
        )),
    }
}

/// Each account that was locked too often within a day, by the last lock of it that made it
/// so, with how often.
pub(super) fn guessed_at(locks: &[LockedOut]) -> Vec<(&LockedOut, usize)> {
    let mut often: Vec<(&LockedOut, usize)> = Vec::new();
    for lock in locks.iter().filter(|lock| fell(lock)) {
        let times = locks
            .iter()
            .filter(|other| fell(other) && same_account(&other.account, &lock.account))
            .filter(|other| other.at <= lock.at && lock.at - other.at < DAY)
            .count();
        if times >= GUESSES {
            often.retain(|(held, _)| !same_account(&held.account, &lock.account));
            often.push((lock, times));
        }
    }
    often
}

/// Whether the media server locked the account `lock` is on, rather than it being found closed.
const fn fell(lock: &LockedOut) -> bool {
    !matches!(
        lock.standing,
        LockStanding::NotTold {
            why: LockUntold::Unrecorded | LockUntold::Unfinished
        }
    )
}

/// Somebody may be guessing at the password of the account `lock` is on.
pub(super) fn guessed(lock: &LockedOut, times: usize) -> Problem {
    let name = named(lock);
    Problem::new(
        GUESSED_AT,
        format!(
            "{name}'s account was locked {times} times within a day after wrong passwords, last \
             at {}, so somebody may be guessing at its password",
            Instant::from_seconds(lock.at).said()
        ),
        "None of those tries got in. Somebody who goes on can keep the account locked",
        Remedy::new(format!(
            "Ask {name} whether it was them, and make sure only people who should can reach the \
             media server"
        )),
    )
}

/// Why a lock may go unseen, where one may.
pub(super) fn blind(locks: &LockedOuts) -> Option<Problem> {
    let unlooked = locks.unlooked_since.map(|since| {
        format!(
            "nobody could look for locked accounts at the media server since {}. An account \
             locked since then stays off until it is switched on at the media server or given a \
             new way in",
            Instant::from_seconds(since).said()
        )
    });
    let unread = locks.unread.iter().map(|one| one.met).max().map(|met| {
        format!(
            "the media server's log holds an entry about a locked account that could not be \
             read, met at {}, so somebody may be locked out without being named here",
            Instant::from_seconds(met).said()
        )
    });
    let said: Vec<String> = unlooked.into_iter().chain(unread).collect();
    (!said.is_empty()).then(|| {
        Problem::new(
            UNLOOKED,
            said.join(". And "),
            "Somebody who cannot sign in may be locked out without being named here",
            Remedy::new(
                "Make sure the media server runs, and give anybody who cannot sign in a new way \
                 in",
            )
            .with_detail("lemonfiber reissue <name>"),
        )
    })
}

/// The decline service does not answer.
pub(super) fn silent() -> Problem {
    Problem::new(
        UNLOOKED,
        "the decline service does not answer, so an account the media server locked stays closed",
        "It is what lets a locked account in again. Which accounts are locked is not known while \
         it does not answer",
        Remedy::new("Have lemonfiber start it again").with_detail(ASK_FOR_REPAIRS),
    )
}

/// What putting `wrong` right would do.
pub(super) fn offered(wrong: &Wrong) -> Repair {
    let (check, does, effects) = match wrong {
        Wrong::Silent => (
            CHECK.to_owned(),
            format!(
                "Start the decline service again, and wait up to {} seconds for it to answer",
                RESTART.longest().as_secs()
            ),
            "It then lets in every account whose lock is over. An invitation's link does not open \
             while it starts",
        ),
        Wrong::LeftClosed(lock) => (
            reported_as(lock),
            format!(
                "Open {}'s account again, as it was before the media server locked it",
                named(lock)
            ),
            "Its person can sign in again with the password they had. Where somebody switched \
             the account off, it stays off",
        ),
    };
    Repair {
        check,
        does,
        effects: vec![effects.to_owned()],
        reversible: false,
    }
}
