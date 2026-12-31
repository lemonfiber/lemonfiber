//! What a household member hears on a stream of their own.
//!
//! The operator's stream is the dashboard, the log lines and what setup is doing, and
//! none of it is narrowed to anybody, so a member is never handed it. A member's
//! stream carries three things and nothing else: their household row, their shelf and
//! what they are playing, each the answer the read gives that member.
//!
//! **Narrowed by the same functions every member's read is.** Each reading is the
//! command [`crate::entitled`] gives a member who asks for it themselves, built by the
//! one function that decides what that read narrows to, so the stream cannot say more
//! than the member's own reads would — not a second copy of that answer written here.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::http::Method;
use lemonfiber_core::app::{dispatch, Command, Ctx, MemberCall, Outcome};
use lemonfiber_core::household::Told;
use lemonfiber_core::model::kind::Kind;
use lemonfiber_core::model::{HeldReport, HouseholdReport, PlayingReport};
use lemonfiber_error::household::Obstacle;
use lemonfiber_error::{Code, Problem};
use tokio::sync::Mutex;
use tokio::time::Instant;

use super::live::Gathers;
use super::wire::{EventKind, Rendered};
use crate::admission::Caller;
use crate::entitled::{their_household, their_playing, their_shelf};
use crate::read::table::{A_SHELF, HELD, PLAYING, REQUESTS};

/// How often what a member is playing is read again while they listen.
///
/// Slower than the dashboard's tick, because each reading is a question to the media
/// server on one person's behalf, and fast enough that a film started is heard about
/// before anybody wonders whether it was.
pub const PLAYING_EVERY: Duration = Duration::from_secs(5);

/// How often a member's household row and shelf are read again while they listen.
///
/// They move when somebody asks for something or something arrives, which is minutes
/// rather than seconds, and the shelf is the largest of the three answers.
pub const ROWS_EVERY: Duration = Duration::from_secs(60);

/// One member's stream: what to ask, for whom, and what was last said.
pub struct Theirs {
    /// The world a member's reads run against.
    ctx: Arc<Ctx>,
    /// The member's id, which is what makes this stream theirs.
    member: String,
    /// When each pace last came round, and what was last said of each kind.
    heard: Mutex<Heard>,
}

/// When each reading was last made, and what it said.
#[derive(Default)]
struct Heard {
    /// When what is playing was last read.
    playing: Option<Instant>,
    /// When the household row and the shelf were last read.
    rows: Option<Instant>,
    /// The last envelope said of each kind, so an unchanged one is not said again.
    said: BTreeMap<Kind, String>,
}

impl Theirs {
    /// A stream for the member a caller acts as, or none for a caller who is not one.
    ///
    /// The commands are only a member's once the decision has narrowed them to one, and
    /// a caller who is not a member would be handed them as asked, which is the
    /// household's whole view. So no such stream exists for anybody else.
    #[must_use]
    pub fn for_member(ctx: Arc<Ctx>, caller: &Caller) -> Option<Self> {
        let member = caller.member()?.to_owned();
        Some(Self {
            ctx,
            member,
            heard: Mutex::new(Heard::default()),
        })
    }

    /// The id of the member this stream is theirs.
    #[must_use]
    pub fn member(&self) -> &str {
        &self.member
    }
}

#[async_trait]
impl Gathers for Theirs {
    async fn gather(&self, joined: bool) -> Vec<Rendered> {
        self.gathered(joined).await
    }
}

impl Theirs {
    /// What is said this time round: every reading whose pace has come round, and of
    /// those only what changed since it was last said, unless the listener has just
    /// joined and holds nothing yet.
    async fn gathered(&self, joined: bool) -> Vec<Rendered> {
        let mut heard = self.heard.lock().await;
        let now = Instant::now();
        let mut asking = Vec::new();
        if joined || due(heard.rows, ROWS_EVERY, now) {
            heard.rows = Some(now);
            asking.extend([Reading::Household, Reading::Held]);
        }
        if joined || due(heard.playing, PLAYING_EVERY, now) {
            heard.playing = Some(now);
            asking.push(Reading::Playing);
        }
        let mut read = Vec::new();
        for reading in asking {
            read.extend(self.answered(reading).await);
        }
        let mut said = Vec::new();
        for (reading, rendered, met) in read {
            let previous = heard
                .said
                .insert(rendered.kind(), rendered.said().to_owned());
            if joined || previous.as_deref() != Some(rendered.said()) {
                let told = MemberCall {
                    operation: &format!("{} {}", Method::GET, reading.read()),
                    met,
                }
                .told(&self.ctx);
                said.push(if told { rendered } else { rendered.untold() });
            }
        }
        said
    }

    /// One reading, narrowed to the member and worded for them, as the event it is said
    /// as, with the fault of the stack it tells them of. Nothing where the answer will not
    /// render.
    async fn answered(&self, reading: Reading) -> Option<(Reading, Rendered, Option<Code>)> {
        let outcome = match dispatch(reading.theirs(&self.member).polled(), &self.ctx).await {
            Ok(outcome) => outcome,
            Err(problem) => reading.unread(&problem),
        };
        let event = reading.event();
        let Told { outcome, fault } = outcome.for_household();
        Rendered::of(event, &outcome)
            .filter(|_| outcome.kind() == event.kind())
            .map(|rendered| (reading, rendered, fault))
    }
}

/// The three things a member's stream reads, and nothing else it could be asked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// Their household row.
    Household,
    /// Their shelf.
    Held,
    /// What they are playing.
    Playing,
}

impl Reading {
    /// The kind of event the reading is said as.
    const fn event(self) -> EventKind {
        match self {
            Self::Household => EventKind::Household,
            Self::Held => EventKind::Held,
            Self::Playing => EventKind::Playing,
        }
    }

    /// Where a member asks for the reading themselves.
    const fn read(self) -> &'static str {
        match self {
            Self::Household => REQUESTS,
            Self::Held => HELD,
            Self::Playing => PLAYING,
        }
    }

    /// The command narrowed to `member`, by the same functions that narrow it when the
    /// member asks for it themselves.
    fn theirs(self, member: &str) -> Command {
        match self {
            Self::Household => their_household(member),
            Self::Held => their_shelf(member, A_SHELF),
            Self::Playing => their_playing(member),
        }
    }

    /// The reading where `problem` stopped it, said as unread by the problem's code
    /// rather than as empty.
    fn unread(self, problem: &Problem) -> Outcome {
        let findings = vec![Obstacle::new(problem.code, problem.summary.clone())];
        match self {
            Self::Household => Outcome::Household(HouseholdReport {
                findings,
                ..HouseholdReport::default()
            }),
            Self::Held => Outcome::Held(HeldReport {
                findings,
                ..HeldReport::default()
            }),
            Self::Playing => Outcome::Playing(PlayingReport {
                findings,
                ..PlayingReport::default()
            }),
        }
    }
}

/// What is playing where `problem` stopped the reading, said as unread rather than as
/// nothing playing.
pub(super) fn playing_unread(problem: &Problem) -> Outcome {
    Reading::Playing.unread(problem)
}

/// Whether a pace that last came round at `last` has come round again.
pub(super) fn due(last: Option<Instant>, every: Duration, now: Instant) -> bool {
    last.is_none_or(|last| now.duration_since(last) >= every)
}

#[cfg(test)]
mod tests;
