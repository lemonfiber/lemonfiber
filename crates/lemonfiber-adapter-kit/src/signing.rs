//! Signing in to an upstream that shuts out whoever presents a wrong account too often, or
//! signs in too often at all.
//!
//! An account the upstream refused is not presented to it again by itself: not until it is
//! another one, the upstream was given it or did not answer in between, or it forgot the
//! refusal; and never as often as the upstream shuts out at. Where the upstream counts whoever
//! asks, whatever the account, that number is of all of them together. An account it was not shown
//! yet waits rather than reaches it, and leaves a place to the one it took last. An act the operator asked for may
//! present it once more within that number. An upstream that answers it is shut said nothing of
//! the password, so that is no refusal, and it is left alone for a while. Where the upstream
//! counts every sign-in, half of what it lets through is left to everybody else, and
//! [`Session`] opens one for all who ask at once.
//!
//! What was presented is held in memory alone, as a hash under a key of this process.

use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::hash::{BuildHasher as _, RandomState};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::Semaphore;
use tokio::time::Instant;

pub(crate) mod acting;
mod session;

pub(crate) use acting::{continued, for_the_operator};
pub use session::Session;

/// How many sign-ins an upstream lets through within a time, good ones counted too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    /// How many it lets through.
    pub sign_ins: u32,
    /// Within how long.
    pub within: Duration,
}

impl Rate {
    /// How many of them are the adapter's.
    fn ours(self) -> usize {
        usize::try_from(at_least_one(self.sign_ins / 2)).unwrap_or(1)
    }
}

/// Whose wrong sign-ins an upstream counts together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountedBy {
    /// Those of one account, by the first part of what is presented, whatever its password.
    Account,
    /// Those of whoever asks: from one address or from anywhere, whatever the account.
    WhoeverAsks,
}

/// When one upstream shuts somebody out, and for how long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// How many wrong sign-ins it shuts out at.
    pub shuts_out_at: u32,
    /// Whose it counts together.
    pub counted_by: CountedBy,
    /// How long it counts a wrong sign-in for; none where it never forgets one by itself.
    pub counts_for: Option<Duration>,
    /// Whether taking an account makes it forget each wrong sign-in it counts together with it.
    /// Where that is not known, it does not.
    pub forgets_once_taken: bool,
    /// How many sign-ins are under way at once at most. Held to what may be refused without
    /// the operator asking for it.
    pub at_once: u32,
    /// How long it is left alone once it answered that it is shut.
    pub shut_for: Duration,
    /// Each limit it sets on sign-ins as such.
    pub rates: &'static [Rate],
}

impl Limits {
    /// How often one account is refused at most without the operator asking for it: one below
    /// what an act of theirs may reach.
    #[must_use]
    pub const fn by_itself(self) -> u32 {
        at_least_one(self.shuts_out_at.saturating_sub(2))
    }

    /// How often one account is refused at most, an act of the operator's included.
    #[must_use]
    pub const fn at_most(self) -> u32 {
        at_least_one(self.shuts_out_at.saturating_sub(1))
    }

    fn places(self) -> u32 {
        self.at_once.clamp(1, self.by_itself())
    }

    fn still_counts(self, last: Instant, now: Instant) -> bool {
        self.counts_for
            .is_none_or(|counted| now.duration_since(last) < counted)
    }
}

const fn at_least_one(count: u32) -> u32 {
    if count == 0 {
        1
    } else {
        count
    }
}

/// What an upstream's answer says of the account presented to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judged {
    /// It takes the account.
    Taken,
    /// It refuses the account as a wrong one.
    Refused,
    /// It says it is shut to the account or to whoever asks, whatever the password.
    Shut,
    /// It did not answer, and may have started again since.
    Away,
    /// It says nothing of the account.
    Nothing,
}

/// Why an account was not presented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// The upstream refused it before.
    Refused,
    /// The upstream answered a while ago that it is shut.
    Shut,
    /// The adapter signed in as often as it may for now.
    TooOften,
    /// The upstream was not shown this account yet, and one more refusal could shut everybody
    /// out: other accounts were refused as often as they may be.
    Full {
        /// How long until it may be presented; none where only starting the upstream and its
        /// adapter again makes room.
        clears_in: Option<Duration>,
    },
}

#[derive(Default)]
struct Past {
    refused: u32,
    last: Option<Instant>,
    shut_until: Option<Instant>,
    /// Whether the upstream did not answer since the last refusal.
    was_away: bool,
    /// Whether the operator asked for it since it was presented last.
    is_asked_for: bool,
}

impl Past {
    fn refused_by(&self, limits: Limits, now: Instant) -> u32 {
        let counts = self.last.is_some_and(|last| limits.still_counts(last, now));
        if counts {
            self.refused
        } else {
            0
        }
    }

    /// Why it is not presented, the upstream having counted `counted` refusals and there being
    /// `room` for so many.
    fn holds(&self, counted: u32, room: u32, limits: Limits, now: Instant) -> Option<Held> {
        let may = (self.is_asked_for && counted < room)
            || (self.was_away && counted < limits.by_itself());
        if self.refused_by(limits, now) > 0 && !may {
            return Some(Held::Refused);
        }
        let is_shut = self.shut_until.is_some_and(|until| now < until);
        (is_shut && !self.is_asked_for).then_some(Held::Shut)
    }
}

/// What stands for one account presented, and for those the upstream counts together with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mark {
    account: u64,
    whose: u64,
}

#[derive(Default)]
struct Known {
    /// The account the upstream took last, unless it refused it since.
    taken: Option<Mark>,
    past: HashMap<u64, Past>,
    /// When the upstream refused one of those it counts together.
    wrong: HashMap<u64, VecDeque<Instant>>,
    /// When each sign-in a rate may still count began.
    began: VecDeque<Instant>,
}

impl Known {
    fn holds(&self, mark: Mark, limits: Limits, now: Instant) -> Option<Held> {
        let counted = self.counted(mark, limits, now);
        let room = self.room(mark, limits);
        let past = self.past.get(&mark.account);
        let was_refused = past.is_some_and(|past| past.refused_by(limits, now) > 0);
        if !was_refused && counted >= room {
            let clears_in = self.clears_in(mark, limits, now);
            return Some(Held::Full { clears_in });
        }
        let held = past.and_then(|past| past.holds(counted, room, limits, now));
        held.or_else(|| {
            let is_spent = |rate: &Rate| {
                let within = self
                    .began
                    .iter()
                    .filter(|began| now.duration_since(**began) < rate.within);
                within.count() >= rate.ours()
            };
            limits.rates.iter().any(is_spent).then_some(Held::TooOften)
        })
    }

    /// Below how many refusals the account `mark` stands for may be presented: one is left for
    /// the account the upstream took last, so no other keeps that one out.
    fn room(&self, mark: Mark, limits: Limits) -> u32 {
        let another_is_taken = self
            .taken
            .is_some_and(|taken| taken.whose == mark.whose && taken != mark);
        if another_is_taken {
            limits.by_itself()
        } else {
            limits.at_most()
        }
    }

    /// How many refusals the upstream counts together with one of the account `mark` stands for.
    fn counted(&self, mark: Mark, limits: Limits, now: Instant) -> u32 {
        u32::try_from(self.counting(mark, limits, now).count()).unwrap_or(u32::MAX)
    }

    fn counting(
        &self,
        mark: Mark,
        limits: Limits,
        now: Instant,
    ) -> impl Iterator<Item = Instant> + '_ {
        self.wrong
            .get(&mark.whose)
            .into_iter()
            .flatten()
            .copied()
            .filter(move |refused| limits.still_counts(*refused, now))
    }

    /// How long until the account `mark` stands for has room.
    fn clears_in(&self, mark: Mark, limits: Limits, now: Instant) -> Option<Duration> {
        let counted = self.counting(mark, limits, now).count();
        let room = usize::try_from(self.room(mark, limits)).unwrap_or(1);
        let last = self
            .counting(mark, limits, now)
            .nth(counted.saturating_sub(room))?;
        limits
            .counts_for
            .map(|counted| (last + counted).saturating_duration_since(now))
    }

    fn begin(&mut self, limits: Limits, now: Instant) {
        let Some(longest) = limits.rates.iter().map(|rate| rate.within).max() else {
            return;
        };
        self.began
            .retain(|began| now.duration_since(*began) < longest);
        self.began.push_back(now);
    }
}

/// What stands for `account` under `marks`, whose parts split otherwise are another.
fn marked(marks: &RandomState, account: &[&str]) -> u64 {
    marks.hash_one(account)
}

/// What an upstream made of each account presented to it since the adapter started.
pub struct Signing {
    limits: Limits,
    marks: RandomState,
    under_way: Semaphore,
    known: Mutex<Known>,
}

impl Signing {
    /// Nothing presented yet to an upstream that shuts out as `limits` says.
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            marks: RandomState::new(),
            under_way: Semaphore::new(usize::try_from(limits.places()).unwrap_or(1)),
            known: Mutex::default(),
        }
    }

    /// What `sending`, which presents `account`, comes to, read by `judged`. An account not
    /// known to be taken is presented by one sign-in at a time.
    ///
    /// # Errors
    ///
    /// Why `account` was not presented, `sending` then not having run.
    pub async fn presenting<T>(
        &self,
        account: &[&str],
        sending: impl Future<Output = T>,
        judged: impl FnOnce(&T) -> Judged,
    ) -> Result<T, Held> {
        let mark = self.mark(account);
        let _place = self.under_way.acquire_many(self.places(mark)).await.ok();
        self.begun(mark)?;
        let answer = sending.await;
        self.note(mark, judged(&answer));
        Ok(answer)
    }

    /// Note that the upstream did not answer: it may have started again and count from none, so
    /// each account it refused may be presented again, within what is refused at most without
    /// the operator asking for it.
    pub fn away(&self) {
        for past in self.known().past.values_mut() {
            past.was_away = true;
        }
    }

    /// Note that the operator asked for an act that presents `account`: it may be presented once
    /// more, below the number the upstream shuts out at.
    pub fn asked_for(&self, account: &[&str]) {
        let mark = self.mark(account);
        if let Some(past) = self.known().past.get_mut(&mark.account) {
            past.is_asked_for = true;
        }
    }

    /// Note that the upstream was given `account`, so that it takes it from now on.
    pub fn given(&self, account: &[&str]) {
        let mark = self.mark(account);
        let mut known = self.known();
        known.past.remove(&mark.account);
        known.taken = Some(mark);
    }

    /// How many of the places a sign-in presenting what `mark` stands for takes: all of them
    /// where the upstream did not take it last, and otherwise so many that those beside it, all
    /// refused, stay below the number it shuts out at.
    fn places(&self, mark: Mark) -> u32 {
        let known = self.known();
        let places = self.limits.places();
        if known.taken != Some(mark) {
            return places;
        }
        let counted = known.counted(mark, self.limits, Instant::now());
        let left = self.limits.at_most().saturating_sub(counted);
        places.div_ceil(left.clamp(1, places))
    }

    /// The sign-in presenting what `mark` stands for counted as begun, or why it may not begin.
    fn begun(&self, mark: Mark) -> Result<(), Held> {
        let now = Instant::now();
        let mut known = self.known();
        if let Some(past) = known.past.get_mut(&mark.account) {
            past.is_asked_for |= acting::taken_up();
        }
        if let Some(held) = known.holds(mark, self.limits, now) {
            return Err(held);
        }
        known.begin(self.limits, now);
        Ok(())
    }

    fn note(&self, mark: Mark, judged: Judged) {
        let now = Instant::now();
        let limits = self.limits;
        let mut known = self.known();
        match judged {
            Judged::Taken => {
                known.past.remove(&mark.account);
                if limits.forgets_once_taken {
                    known.wrong.remove(&mark.whose);
                }
                known.taken = Some(mark);
            }
            Judged::Refused => {
                known.taken = known.taken.filter(|taken| *taken != mark);
                let wrong = known.wrong.entry(mark.whose).or_default();
                wrong.retain(|refused| limits.still_counts(*refused, now));
                wrong.push_back(now);
                let past = known.past.entry(mark.account).or_default();
                *past = Past {
                    refused: past.refused_by(limits, now).saturating_add(1),
                    last: Some(now),
                    ..Past::default()
                };
            }
            Judged::Shut => {
                let past = known.past.entry(mark.account).or_default();
                past.shut_until = Some(now + limits.shut_for);
                past.is_asked_for = false;
            }
            Judged::Away => known.past.entry(mark.account).or_default().was_away = true,
            Judged::Nothing => {}
        }
    }

    fn mark(&self, account: &[&str]) -> Mark {
        let whose = match self.limits.counted_by {
            CountedBy::Account => account.first(),
            CountedBy::WhoeverAsks => None,
        };
        Mark {
            account: marked(&self.marks, account),
            whose: self.marks.hash_one(whose),
        }
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests;
