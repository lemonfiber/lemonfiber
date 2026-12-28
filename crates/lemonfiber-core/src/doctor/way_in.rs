//! Whether the household reaches the media server: its page asked for as the household
//! asks, through the stream guard in front of it, at the port the guard publishes,
//! presenting nothing.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::stream::guard;

use super::{Category, Check, Finding, Verdict};
use crate::docker::{Service, State};
use crate::error::codes::library::SHUT_OUT;
use crate::error::{Problem, Remedy};
use crate::ports::http::{Http, Method, Request};
use crate::wiring::Fillers;

/// The name this check and anything answering it share.
const CHECK: &str = "services.way-in";

/// The heading an operator reads this under.
const TITLE: &str = "The household reaches the media server";

/// How long the answer may take: longer than a guard takes to give up connecting to a
/// media server it cannot reach, so what it says then is what is read.
const WITHIN: Duration = Duration::from_secs(8);

/// One of the two services on the way, with how it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Standing {
    /// Its id.
    id: String,
    /// What it is called in front of an operator.
    name: String,
    /// How it stands.
    state: State,
}

/// The household's way in to the media server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WayIn {
    /// The stream guard.
    guard: Standing,
    /// The media server behind it.
    server: Standing,
    /// The port the guard publishes.
    port: u16,
}

/// What keeps the household out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Shut {
    /// The guard could not connect to the media server.
    Unreached,
    /// The media server did not answer the guard in time.
    Unanswered,
    /// The guard holds nothing to enforce, so it lets nobody through.
    Unheld,
    /// Nothing answered at the guard's port, for this reason.
    Silent(String),
}

impl Shut {
    /// What the guard answering `status` says keeps the household out, where it says so.
    const fn said(status: u16) -> Option<Self> {
        match status {
            502 => Some(Self::Unreached),
            503 => Some(Self::Unheld),
            504 => Some(Self::Unanswered),
            _ => None,
        }
    }
}

impl WayIn {
    /// The way in through what `fillers` settles, each service standing as `surveyed` says;
    /// nothing where nothing guards the household's streams, nothing serves its library or
    /// the guard publishes no port.
    #[must_use]
    pub(crate) fn of(fillers: &Fillers, surveyed: &[Service]) -> Option<Self> {
        let (guarding, _) = fillers.filling(guard::CAPABILITY)?;
        let (serving, _) = fillers.filling(serve::CAPABILITY)?;
        let server = fillers.fronted_by(serving).unwrap_or(serving);
        let standing = |id: &str, name: &str| Standing {
            id: id.to_owned(),
            name: name.to_owned(),
            state: surveyed
                .iter()
                .find(|one| one.id == id)
                .map_or(State::Absent, |one| one.state),
        };
        Some(Self {
            guard: standing(&guarding.id, &guarding.name),
            server: standing(&server.id, &server.name),
            port: guarding.published?,
        })
    }

    /// The guard's id.
    pub(crate) fn guard(&self) -> &str {
        &self.guard.id
    }

    /// Which of the two is not up, where one is not.
    fn waiting(&self) -> Option<&Standing> {
        [&self.guard, &self.server].into_iter().find(|one| {
            !matches!(
                one.state,
                State::Running | State::Healthy | State::Unhealthy
            )
        })
    }

    /// What keeps the household out, asked for now over `http`; nothing where they get in,
    /// or where either service is not up to be judged.
    pub(crate) async fn shut(&self, http: &dyn Http) -> Option<Shut> {
        if self.waiting().is_some() {
            return None;
        }
        let asked = Request {
            method: Method::Get,
            url: format!("http://{}:{}/", crate::project::entry::LOOPBACK, self.port),
            headers: Vec::new(),
            body: None,
            pinned: None,
            deadline: Some(WITHIN),
        };
        match http.send(&asked).await {
            Ok(answer) => Shut::said(answer.status),
            Err(unreachable) if unreachable.connected => Some(Shut::Unanswered),
            Err(unreachable) => Some(Shut::Silent(unreachable.reason)),
        }
    }

    /// What `shut` comes to, as a problem naming the way out.
    fn problem(&self, shut: &Shut) -> Problem {
        let (guard, server) = (&self.guard.name, &self.server.name);
        let again =
            Remedy::new("Start the stack again, which puts the two back on the network they share")
                .with_detail("lemonfiber up");
        let read = |one: &Standing| {
            Remedy::new(format!("Read what {} says for itself", one.name))
                .with_detail(format!("lemonfiber logs {}", one.id))
        };
        let (found, way_out, then) = match shut {
            Shut::Unreached => (
                format!("{guard} answers that it cannot reach {server}"),
                again,
                read(&self.server),
            ),
            Shut::Unanswered => (
                format!("{server} did not answer through {guard} in time"),
                read(&self.server),
                again,
            ),
            Shut::Unheld => (
                format!("{guard} answers that it does not know yet what to let through"),
                Remedy::new("Wire the stack again, which tells it").with_detail("lemonfiber seed"),
                read(&self.guard),
            ),
            Shut::Silent(why) => (
                format!("nothing answers at {guard}'s port {}: {why}", self.port),
                again,
                read(&self.guard),
            ),
        };
        Problem::new(
            SHUT_OUT,
            format!("Your household cannot reach {server}"),
            format!(
                "{server} runs, and every request at the address an invitation names fails \
                 before it gets there. Nobody can watch anything until that is put right."
            ),
            way_out,
        )
        .or_try(then)
        .with_detail(found)
    }
}

/// Asks for the media server's page the way the household does.
pub(crate) struct WayInCheck {
    /// Asks over HTTP.
    http: Arc<dyn Http>,
    /// The way in, or why there is none to ask.
    way: Result<WayIn, String>,
}

impl WayInCheck {
    /// A check over `way`, asked over `http`.
    #[must_use]
    pub(crate) fn new(http: Arc<dyn Http>, way: Result<WayIn, String>) -> Self {
        Self { http, way }
    }

    /// What asking came to.
    async fn verdict(&self) -> Verdict {
        let way = match &self.way {
            Ok(way) => way,
            Err(why) => {
                return Verdict::Skipped {
                    reason: why.clone(),
                }
            }
        };
        if let Some(waiting) = way.waiting() {
            let how = if waiting.state == State::Starting {
                "is still starting"
            } else {
                "is not running"
            };
            return Verdict::Skipped {
                reason: format!(
                    "{} {how}, so the household's way in was not asked",
                    waiting.name
                ),
            };
        }
        match way.shut(self.http.as_ref()).await {
            None => Verdict::Pass {
                note: Some(format!(
                    "{} answers through {}",
                    way.server.name, way.guard.name
                )),
            },
            Some(shut) => Verdict::Fail(way.problem(&shut)),
        }
    }
}

#[async_trait]
impl Check for WayInCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        let finding = Finding::in_category(Category::Services, CHECK, TITLE, self.verdict().await);
        vec![match &self.way {
            Ok(way) => finding.about(&way.server.id),
            Err(_) => finding,
        }]
    }
}

#[cfg(test)]
mod tests;
