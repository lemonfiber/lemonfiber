//! Whether the household reaches the media server: its page asked for as the household
//! asks, presenting nothing. That is through the stream guard in front of it, at the port
//! the guard publishes, or at the media server's own port where it lets the household in
//! itself and the guard passes it nothing.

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

/// How long the answer may take where what every service is doing waits for it: a page
/// answered at once where all is well, so a reading asked for because something is wrong is
/// not held up by what is wrong.
pub(crate) const AT_A_GLANCE: Duration = Duration::from_secs(2);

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
    /// The stream guard, where the household comes through it.
    guard: Option<Standing>,
    /// The media server.
    server: Standing,
    /// The port the household asks at: the guard's, or the media server's own.
    port: u16,
}

/// What keeps the household out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Shut {
    /// The guard could not connect to the media server.
    Unreached,
    /// The media server did not answer the guard in time.
    Unanswered,
    /// No answer came within the wait.
    Late,
    /// The guard holds nothing to enforce, so it lets nobody through.
    Unheld,
    /// The port the household asks at refused them, or broke off, for this reason.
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

    /// Whether this is known, rather than a wait that ran out before anything was.
    pub(crate) const fn is_definite(&self) -> bool {
        !matches!(self, Self::Late)
    }
}

impl WayIn {
    /// The way in through what `fillers` settles, each service standing as `surveyed` says,
    /// past the guard where the media server is `open` to the household itself; nothing
    /// where nothing guards the household's streams, nothing serves its library or what the
    /// household asks at publishes no port.
    #[must_use]
    pub(crate) fn of(fillers: &Fillers, open: bool, surveyed: &[Service]) -> Option<Self> {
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
        let asked = if open { server } else { guarding };
        Some(Self {
            guard: (!open).then(|| standing(&guarding.id, &guarding.name)),
            server: standing(&server.id, &server.name),
            port: asked.published?,
        })
    }

    /// The service the household asks at: the guard, or the media server itself.
    const fn asked(&self) -> &Standing {
        match &self.guard {
            Some(guard) => guard,
            None => &self.server,
        }
    }

    /// The id of the service the household asks at.
    pub(crate) fn asked_at(&self) -> &str {
        &self.asked().id
    }

    /// Which of the services on the way is not up, where one is not.
    fn waiting(&self) -> Option<&Standing> {
        [self.asked(), &self.server].into_iter().find(|one| {
            !matches!(
                one.state,
                State::Running | State::Healthy | State::Unhealthy
            )
        })
    }

    /// What keeps the household out, asked for now over `http` and answered `within` that
    /// long; nothing where they get in, or where either service is not up to be judged.
    pub(crate) async fn shut(&self, http: &dyn Http, within: Duration) -> Option<Shut> {
        if self.waiting().is_some() {
            return None;
        }
        let asked = Request {
            method: Method::Get,
            url: format!("http://{}:{}/", crate::project::entry::LOOPBACK, self.port),
            headers: Vec::new(),
            body: None,
            pinned: None,
            deadline: Some(within),
        };
        match http.send(&asked).await {
            Ok(answer) => self.guard.as_ref().and_then(|_| Shut::said(answer.status)),
            Err(unreachable) if unreachable.timed_out => Some(Shut::Late),
            Err(unreachable) => Some(Shut::Silent(unreachable.reason)),
        }
    }

    /// What `shut` comes to, as a problem naming the way out.
    fn problem(&self, shut: &Shut) -> Problem {
        let (asked, server) = (&self.asked().name, &self.server.name);
        let again = Remedy::new(if self.guard.is_some() {
            "Start the stack again, which puts the two back on the network they share"
        } else {
            "Start the stack again"
        })
        .with_detail("lemonfiber up");
        let read = |one: &Standing| {
            Remedy::new(format!("Read what {} says for itself", one.name))
                .with_detail(format!("lemonfiber logs {}", crate::shell::word(&one.id)))
        };
        let (found, way_out, then) = match shut {
            Shut::Unreached => (
                format!("{asked} answers that it cannot reach {server}"),
                again,
                read(&self.server),
            ),
            Shut::Unanswered | Shut::Late => (
                if self.guard.is_some() {
                    format!("{server} did not answer through {asked} in time")
                } else {
                    format!("{server} did not answer in time")
                },
                read(&self.server),
                again,
            ),
            Shut::Unheld => (
                format!("{asked} answers that it does not know yet what to let through"),
                Remedy::new("Wire the stack again, which tells it").with_detail("lemonfiber seed"),
                read(self.asked()),
            ),
            Shut::Silent(why) => (
                format!("nothing answers at {asked}'s port {}: {why}", self.port),
                again,
                read(self.asked()),
            ),
        };
        Problem::new(
            SHUT_OUT,
            format!("Your household cannot reach {server}"),
            format!(
                "{server} runs, and every request at the address your household asks at fails. \
                 Nobody can watch anything until that is put right."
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
        match way.shut(self.http.as_ref(), WITHIN).await {
            None => Verdict::Pass {
                note: Some(way.guard.as_ref().map_or_else(
                    || format!("{} answers", way.server.name),
                    |guard| format!("{} answers through {}", way.server.name, guard.name),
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
