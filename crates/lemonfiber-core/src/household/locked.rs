//! Which accounts the media server locked after wrong passwords, as the decline service
//! recorded it, and which of those locks still stand.

use std::collections::BTreeMap;

use crate::accesses::{on_record, OnRecord};
use crate::app::Ctx;
use crate::instant::Instant;
use crate::ports::service::{
    Declining, Failure, LockStanding, LockUntold, LockedOut, LockedOuts, Member,
};

/// How long after a lock's end the service may take to let the account in again, in seconds.
const SETTLING: u64 = 60;

/// What the decline service answered about the accounts that were locked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Asked {
    /// Nothing here looks for locks: the media server lifts its own.
    NotNeeded,
    /// It did not answer, so nobody's lock is known.
    Unanswered,
    /// What it recorded.
    Read(LockedOuts),
}

/// What `service` recorded of the accounts that were locked.
pub(crate) async fn asked(service: &dyn Declining) -> Asked {
    match service.locks().await {
        Ok(locks) => Asked::Read(locks),
        Err(Failure::Unsupported { .. }) => Asked::NotNeeded,
        Err(_) => Asked::Unanswered,
    }
}

/// How an account that was locked stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stands {
    /// No password opens it until the lock is over.
    Held,
    /// The lock is over and the account is still closed.
    LeftClosed,
    /// Somebody switched it off meanwhile.
    SwitchedOff,
    /// It is closed, and who closed it could not be told.
    NotTold(LockUntold),
}

/// One account's lock and how it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Closed<'a> {
    /// The lock.
    pub(crate) lock: &'a LockedOut,
    /// How it stands.
    pub(crate) stands: Stands,
}

/// What a lock is judged against.
pub(crate) struct Against<'a> {
    /// The accounts the media server holds, none where they could not be read.
    pub(crate) accounts: Option<&'a [Member]>,
    /// When each account was last given a new way in, by its id.
    pub(crate) resets: &'a BTreeMap<String, Instant>,
    /// The moment it is judged at.
    pub(crate) now: Instant,
}

impl Against<'_> {
    /// Whether the account `lock` is on is there and `so`, accounts that could not be read
    /// counting as both, so nobody locked out goes unnamed.
    fn may_be(&self, lock: &LockedOut, so: fn(&Member) -> bool) -> bool {
        self.accounts.is_none_or(|accounts| {
            accounts
                .iter()
                .any(|account| same_account(&account.id, &lock.account) && so(account))
        })
    }

    /// Whether the account was given a new way in since `lock`.
    fn opened_since(&self, lock: &LockedOut) -> bool {
        self.resets
            .iter()
            .any(|(id, at)| same_account(id, &lock.account) && at.seconds() >= lock.at)
    }

    /// How `lock` stands, nothing where it is over or its account is gone.
    fn standing(&self, lock: &LockedOut) -> Option<Stands> {
        let there = self.may_be(lock, |_| true);
        let off = self.may_be(lock, |account| account.access.disabled);
        match lock.standing {
            LockStanding::Lifted => None,
            LockStanding::Held if off && self.accounts.is_some() => Some(Stands::SwitchedOff),
            LockStanding::Held if self.now.seconds() <= lock.until.saturating_add(SETTLING) => {
                there.then_some(Stands::Held)
            }
            LockStanding::Held => there.then_some(Stands::LeftClosed),
            LockStanding::LeftOff => off.then_some(Stands::SwitchedOff),
            LockStanding::NotTold {
                why: LockUntold::Unrecorded,
            } => (there && !self.opened_since(lock))
                .then_some(Stands::NotTold(LockUntold::Unrecorded)),
            LockStanding::NotTold { why } => off.then_some(Stands::NotTold(why)),
        }
    }
}

/// When each account was last given a new way in, by its id, none known where the record
/// cannot be read.
pub(crate) fn resets(ctx: &Ctx) -> BTreeMap<String, Instant> {
    let OnRecord::Read(held) = on_record(ctx) else {
        return BTreeMap::new();
    };
    held.accounts
        .into_iter()
        .filter_map(|(id, access)| Some((id, access.reset?)))
        .collect()
}

/// Whether two ids the media server wrote name one account: it writes one with and without
/// dashes, and in either case.
pub(crate) fn same_account(one: &str, other: &str) -> bool {
    let plain = |id: &str| id.replace('-', "").to_lowercase();
    plain(one) == plain(other)
}

/// Every account of `locks` that is closed still, by its newest lock, an administrator's first.
pub(crate) fn closed<'a>(locks: &'a [LockedOut], against: &Against<'_>) -> Vec<Closed<'a>> {
    let mut closed: Vec<Closed<'a>> = newest(locks)
        .into_iter()
        .filter_map(|lock| against.standing(lock).map(|stands| Closed { lock, stands }))
        .collect();
    closed.sort_by_key(|one| !one.lock.administrator);
    closed
}

/// The newest lock of each account, in the order the accounts were first locked.
fn newest(locks: &[LockedOut]) -> Vec<&LockedOut> {
    let mut newest: Vec<&LockedOut> = Vec::new();
    for lock in locks {
        let held = newest
            .iter_mut()
            .find(|held| same_account(&held.account, &lock.account));
        match held {
            Some(held) if held.at <= lock.at => *held = lock,
            Some(_) => {}
            None => newest.push(lock),
        }
    }
    newest
}

impl Closed<'_> {
    /// How it stands, in words for the operator.
    pub(crate) fn said(&self) -> String {
        let name = named(self.lock);
        let at = Instant::from_seconds(self.lock.at).said();
        let until = Instant::from_seconds(self.lock.until).said();
        let command = reissue(name);
        match self.stands {
            Stands::Held => format!(
                "{name}'s account was locked at {at} after wrong passwords, and nobody can sign \
                 in with it until {until}. Devices that were signed in go on. {command} gives a \
                 new way in at once"
            ),
            Stands::LeftClosed => format!(
                "{name}'s account was locked at {at} after wrong passwords and should have been \
                 let in again at {until}, but is still closed{}. {command} gives a new way in",
                refused(self.lock)
            ),
            Stands::SwitchedOff => format!(
                "{name}'s account was locked at {at} after wrong passwords, and somebody \
                 switched it off meanwhile, so it stays off. {command} gives a new way in"
            ),
            Stands::NotTold(LockUntold::Unrecorded) => format!(
                "no password opens {name}'s account, and nothing records why. {command} gives a \
                 new way in"
            ),
            Stands::NotTold(why) => format!(
                "{name}'s account is off since about {at}. lemonfiber could not tell whether the \
                 media server or somebody switched it off, because {}, so it stays off. \
                 Switching it on at the media server lets the person in",
                untold(why)
            ),
        }
    }
}

/// Since when the media server refuses to let the account `lock` is on be opened, as the end
/// of a sentence, where it does.
fn refused(lock: &LockedOut) -> String {
    lock.refused_since.map_or_else(String::new, |since| {
        format!(
            ", as the media server has refused to let it be opened since {}",
            Instant::from_seconds(since).said()
        )
    })
}

/// Whom the account `lock` is on is named as: by its id where the media server gave no name.
pub(crate) fn named(lock: &LockedOut) -> &str {
    lock.name.as_deref().unwrap_or(&lock.account)
}

/// The command that gives `name` a new way in, to be copied into a shell.
pub(crate) fn reissue(name: &str) -> String {
    let plain = !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric());
    if plain {
        return format!("lemonfiber reissue {name}");
    }
    format!("lemonfiber reissue {}", crate::shell::posix(name))
}

/// Why it could not be told who closed an account, as the end of a sentence.
const fn untold(why: LockUntold) -> &'static str {
    match why {
        LockUntold::Late => "it was noticed too long after it happened",
        LockUntold::Ahead => "the media server dates it later than now",
        LockUntold::Uncounted => "the wrong passwords counted do not explain it",
        LockUntold::Unread => "whether its invitation was declined or taken back was not known",
        LockUntold::Refused => "the media server would not let the account be read",
        LockUntold::Unrecorded => "nothing records it",
    }
}

#[cfg(test)]
mod tests;
