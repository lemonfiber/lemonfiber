//! What the record does not hold: each stretch in which nobody listened to the media server,
//! each day whose file is gone, and a clock that jumped; and whom a play may be kept under.

use std::collections::BTreeSet;

use lemonfiber_manifest::Date;
use serde::{Deserialize, Serialize};

use super::record::{day_of, Recorder};
use crate::instant::{Instant, DAY};

/// How many seconds may pass between two answers of the media server with every play between
/// them heard.
pub(super) const HEARS_ON: u64 = 120;

/// How many seconds later than the wake before it a wake is taken for a clock that jumped.
const JUMP: u64 = 7 * DAY;

/// How many seconds a member taken out is remembered for a wake that was under way.
const UNDER_WAY: u64 = 600;

/// A stretch in which nobody listened to the media server, until the backfill has filled it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Unheard {
    /// The first moment of it the backfill has not filled.
    pub(super) from: Instant,
    /// When the media server was heard again.
    pub(super) until: Instant,
}

/// What the recorder hears now, as library cleanup asks before it judges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Listening {
    /// Everything played is heard, and what was played before is filled in or known to be
    /// missing.
    Whole,
    /// The media server has not been heard since then, or never.
    Silent(Option<Instant>),
    /// The backfill is still filling in what was played while nobody listened.
    Filling,
    /// A deletion of the history was cut off and is not finished.
    Deleting,
}

impl Recorder {
    /// Note a wake at `now`, whether the media server `answered` it, and the stretch nobody
    /// listened in before it, where there was one; a stretch older than `keep` seconds is let
    /// go of.
    pub(super) fn woken(&mut self, now: Instant, answered: bool, keep: u64) {
        match self.woken.replace(now) {
            Some(before) if before.since(now) > HEARS_ON => self.turned_back(now),
            Some(before) if now.since(before) > JUMP => self.jumped = Some(now),
            _ => self.jumped = self.jumped.filter(|at| now.since(*at) < DAY),
        }
        self.listening_since.get_or_insert(now);
        self.unanswered = !answered;
        self.unheard.retain(|one| now.since(one.until) < keep);
        if answered {
            let last = self.answered.replace(now);
            if last.is_none_or(|last| now.since(last) > HEARS_ON) {
                self.unheard.push_back(Unheard {
                    from: last.map_or(Instant::EPOCH, |last| last.later(1)),
                    until: now,
                });
                self.done = false;
            }
        }
        if self.unheard.is_empty() {
            self.left.retain(|_, at| now.since(*at) < UNDER_WAY);
        }
    }

    /// Note that the clock was turned back to `now`: what was heard under the later one is
    /// not known to be whole.
    fn turned_back(&mut self, now: Instant) {
        self.jumped = None;
        self.answered = self.answered.map(|at| at.min(now));
        self.unsure = Some(now);
        for one in &mut self.unheard {
            one.from = one.from.min(now);
            one.until = one.until.min(now);
        }
    }

    /// Note that what was played until `at` may be missing.
    pub(super) fn doubted(&mut self, at: Instant) {
        self.unsure = self.unsure.max(Some(at));
    }

    /// Note that a play counted into the day `on` was last heard at `heard`.
    pub(super) fn heard_on(&mut self, on: Date, heard: Option<Instant>) {
        let last = self.heard.entry(on.to_string()).or_default();
        *last = (*last).max(heard.unwrap_or_default());
    }

    /// When a play counted into the day `on` was last heard, where that is kept.
    pub(super) fn last_heard_on(&self, on: Date) -> Option<Instant> {
        self.heard.get(&on.to_string()).copied()
    }

    /// Let go of each day kept in mind that is not among `there`, answering when a play
    /// counted into one of them was last heard.
    pub(super) fn gone(&mut self, there: &[Date]) -> Option<Instant> {
        let gone = self.missing(there);
        let there = named(there);
        self.heard.retain(|on, _| there.contains(on));
        gone
    }

    /// When a play counted into a day that is kept in mind and is not among `there` was last
    /// heard.
    fn missing(&self, there: &[Date]) -> Option<Instant> {
        let there = named(there);
        self.heard
            .iter()
            .filter(|(on, _)| !there.contains(*on))
            .map(|(_, heard)| *heard)
            .max()
    }

    /// The start of the last day on which a play may be missing from the record, whose days
    /// are `there`; none where it holds every one.
    pub(super) fn unsure_until(&self, there: &[Date]) -> Option<Instant> {
        let unheard = self.unheard.iter().map(|one| one.until).max();
        self.unsure
            .max(unheard)
            .max(self.missing(there))
            .map(day_of)
    }

    /// The stretch nobody listened in that ended last, from and until, where any is not filled.
    pub(super) fn last_unheard(&self) -> Option<(Instant, Instant)> {
        self.unheard
            .iter()
            .max_by_key(|one| one.until)
            .map(|one| (one.from, one.until))
    }

    /// What it hears at `now`.
    pub(super) fn listening(&self, now: Instant) -> Listening {
        let heard = self.answered.filter(|_| !self.unanswered);
        if self.forgetting {
            Listening::Deleting
        } else if heard.is_none_or(|at| now.since(at) > HEARS_ON) {
            Listening::Silent(self.answered)
        } else if self.done {
            Listening::Whole
        } else {
            Listening::Filling
        }
    }

    /// Name the member filed under `account` no more as whose the play recorded last was.
    pub(super) fn unname_member(&mut self, account: &str) {
        if let Some(recorded) = self.recorded.as_mut() {
            recorded.named = recorded.named.take().filter(|said| said.account != account);
        }
    }

    /// Note that the member filed under `account` was taken out of the household at `at`.
    pub(super) fn took_out(&mut self, account: &str, at: Instant) {
        self.left.insert(known_by(account), at);
    }

    /// Whether a play of `account` that started at `started` may be kept under it: neither
    /// the history was deleted nor the member taken out since.
    pub(super) fn names(&self, account: &str, started: Instant) -> bool {
        let left = self.left.get(&known_by(account));
        [self.deleted.as_ref(), left]
            .into_iter()
            .flatten()
            .all(|at| started > *at)
    }
}

/// The days `there`, each by its name.
fn named(there: &[Date]) -> BTreeSet<String> {
    there.iter().map(ToString::to_string).collect()
}

/// What a member taken out is remembered by: a digest of their account, never the account.
fn known_by(account: &str) -> String {
    crate::ports::digest::sha256(&format!("left the household: {account}"))
}
