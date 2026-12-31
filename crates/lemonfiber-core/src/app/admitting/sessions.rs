//! The sessions this run has opened, and the answer that hands one over.

use std::collections::HashMap;
use std::time::{Duration, SystemTime};

use serde::Serialize;
use tokio::sync::Mutex;

use crate::admission::Credential;
use crate::instant::Instant;
use crate::ports::digest::same;
use crate::ports::random::Random;
use crate::ports::service::Signed;

/// How many unpredictable bytes a session's secret is drawn from.
const WIDTH: usize = 32;

/// How long a session lasts.
pub const LASTS: Duration = Duration::from_secs(12 * 60 * 60);

/// A session opened, and the moment it stops being one.
///
/// The ending is carried rather than left for a client to work out, because a client
/// that guessed would be a second opinion about who is admitted — and the two would
/// disagree on the day somebody's clock is wrong.
#[derive(Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Admitted {
    /// The secret this session is carried by, sent in the header the per-run token is.
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub token: String,
    /// When it stops being one.
    pub until: Instant,
    /// The household member this session is for, where it is a member's.
    ///
    /// **Absent is the operator**, which is the whole of the discriminator. A second
    /// field naming which kind of person this is could disagree with this one, and
    /// the day they disagreed a client would have to choose which to believe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member: Option<String>,
    /// The member's display name as the media server holds it, where it is a member's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The wake secret drawn beside the session, which a browser holds as a cookie and
    /// no envelope carries.
    #[serde(skip)]
    #[schemars(skip)]
    pub wake: String,
}

impl std::fmt::Debug for Admitted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Admitted")
            .field("until", &self.until)
            .field("member", &self.member)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// What signing out came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SignedOut {
    /// Whether a session this run held was ended.
    pub ended: bool,
}

/// Who a session was opened for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    /// The operator, against the credential that was kept when they signed in.
    Operator(Credential),
    /// A household member, as the media server signed them in.
    Member(Signed),
}

impl Admitted {
    /// This session, carrying the member's display name.
    #[must_use]
    pub fn called(self, name: Option<String>) -> Self {
        Self { name, ..self }
    }
}

impl Opened {
    fn member(&self) -> Option<String> {
        match self {
            Self::Operator(_) => None,
            Self::Member(signed) => Some(signed.id.clone()),
        }
    }
}

struct Session {
    until: SystemTime,
    who: Opened,
    wake: String,
    /// The id of the connected media server a member signed in at, nothing where that is the one
    /// lemonfiber runs.
    server: Option<String>,
}

/// The sessions this run has opened.
#[derive(Default)]
pub struct Sessions {
    held: Mutex<HashMap<String, Session>>,
}

impl Sessions {
    /// A session opened for `who` at `now`; nothing where this machine supplies no
    /// randomness. A member's is one at the media server lemonfiber runs.
    pub async fn opened(
        &self,
        random: &dyn Random,
        now: SystemTime,
        who: Opened,
    ) -> Option<Admitted> {
        self.opened_at(random, now, (who, None)).await
    }

    /// [`Sessions::opened`], a member's being one at the connected media server with the id
    /// `server` where there is one.
    pub(crate) async fn opened_at(
        &self,
        random: &dyn Random,
        now: SystemTime,
        (who, server): (Opened, Option<String>),
    ) -> Option<Admitted> {
        let drawn = |random: &dyn Random| {
            random
                .bytes(WIDTH)
                .filter(|bytes| bytes.len() == WIDTH)
                .map(|bytes| crate::secret::render(&bytes))
        };
        let (token, wake) = drawn(random).zip(drawn(random))?;
        let until = now.checked_add(LASTS)?;
        let opened = Admitted {
            token: token.clone(),
            until: Instant::of(until),
            member: who.member(),
            name: None,
            wake: wake.clone(),
        };
        let mut held = self.held.lock().await;
        held.retain(|_, session| session.until > now);
        let session = Session {
            until,
            who,
            wake,
            server,
        };
        held.insert(token, session);
        Some(opened)
    }

    /// Who the session `offered` was opened for, where it is one still open at `now` and
    /// still stands against the credential `against`.
    pub async fn holds(
        &self,
        offered: Option<&str>,
        now: SystemTime,
        against: Option<&Credential>,
    ) -> Option<Opened> {
        still(self.opened_for(offered, now).await?, against)
    }

    /// Who the session `offered` was opened for, where it is one still open at `now`.
    pub async fn opened_for(&self, offered: Option<&str>, now: SystemTime) -> Option<Opened> {
        let offered = offered?;
        let mut held = self.held.lock().await;
        held.retain(|_, session| session.until > now);
        Some(held.get(offered)?.who.clone())
    }

    /// Who the session the wake secret `offered` was drawn beside was opened for, where it
    /// is one still open at `now`.
    pub async fn woken_for(&self, offered: &str, now: SystemTime) -> Option<Opened> {
        let mut held = self.held.lock().await;
        held.retain(|_, session| session.until > now);
        held.values()
            .find(|session| same(&session.wake, offered))
            .map(|session| session.who.clone())
    }

    /// End every session opened for `member` at `at` or before it.
    pub(crate) async fn ended_at(&self, member: &str, at: Instant) {
        let last = at.seconds().saturating_add(LASTS.as_secs());
        self.held.lock().await.retain(|_, session| {
            session.who.member().as_deref() != Some(member)
                || Instant::of(session.until).seconds() > last
        });
    }

    /// End every session a member opened at another media server than `server`: the id of the
    /// connected one, nothing where it is the one lemonfiber runs.
    pub(crate) async fn only_at(&self, server: Option<&str>) {
        self.held.lock().await.retain(|_, session| {
            matches!(session.who, Opened::Operator(_)) || session.server.as_deref() == server
        });
    }

    /// End the session `offered`, answering whether it was one this run held.
    pub async fn ended(&self, offered: &str) -> bool {
        self.held.lock().await.remove(offered).is_some()
    }
}

/// `opened`, where it still stands against the credential kept now: an operator's session
/// stands only while the password it was opened against does.
#[must_use]
pub fn still(opened: Opened, against: Option<&Credential>) -> Option<Opened> {
    match opened {
        Opened::Operator(held) if Some(&held) == against => Some(Opened::Operator(held)),
        Opened::Operator(_) => None,
        member @ Opened::Member(_) => Some(member),
    }
}
