//! Whether each service the stack runs is on its feet.

use std::time::Duration;

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::Ctx;
use crate::docker::{Service, State as Doing};
use crate::error::codes::stack::{SERVICE_DOWN, SERVICE_UNWELL};
use crate::error::{Problem, Remedy, State};

/// The name this check and anything answering it share.
const CHECK: &str = "services.standing";

/// The heading an operator reads this under.
const TITLE: &str = "Services on their feet";

/// How often the services are looked at again while one of them is starting.
const AGAIN: Duration = Duration::from_secs(1);

/// How many times they are looked at again.
const LOOKS: usize = 6;

/// Whether each service stays up, whether the disk they keep their own files on has room for
/// one to start again, which volumes no container has where their files may lie in one, and
/// which hold files a service uses no more.
pub(crate) fn on_their_feet(ctx: &Ctx) -> [Box<dyn Check>; 4] {
    [
        Box::new(StandingCheck::new(ctx.clone())),
        Box::new(super::services_room::ServicesRoomCheck::new(ctx.clone())),
        Box::new(super::adrift::AdriftCheck::new(ctx.clone())),
        Box::new(super::kept_apart::KeptApartCheck::new(ctx.clone())),
    ]
}

/// Names each service that does not stay up, and each whose own check fails.
pub(crate) struct StandingCheck {
    /// The machine whose services are read.
    ctx: Ctx,
    /// How long to wait before looking again.
    again: Duration,
}

impl StandingCheck {
    /// A check of the services of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx, again: AGAIN }
    }

    /// What the services come to, with what the disk says where one is down.
    async fn judged(&self) -> Verdict {
        let read = self.read().await;
        let is_down = read
            .as_ref()
            .is_some_and(|services| services.iter().any(down));
        let because = if is_down {
            crate::space::run::no_room_to_start(&self.ctx).await
        } else {
            None
        };
        verdict(read.as_deref(), because.as_deref())
    }

    /// The services as they stand, looked at again while one starts and none has fallen, and
    /// nothing where they cannot be read.
    async fn read(&self) -> Option<Vec<Service>> {
        let mut services = self.services().await?;
        for _ in 0..LOOKS {
            let is_starting = services.iter().any(|one| one.state == Doing::Starting);
            if !is_starting || services.iter().any(down) {
                break;
            }
            tokio::time::sleep(self.again).await;
            services = self.services().await?;
        }
        Some(services)
    }

    /// The services as they stand now.
    async fn services(&self) -> Option<Vec<Service>> {
        crate::app::engine::status(&self.ctx, &[])
            .await
            .ok()
            .map(|report| report.services)
    }
}

#[async_trait]
impl Check for StandingCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            self.judged().await,
        )]
    }
}

/// Whether `service` does not stay up.
const fn down(service: &Service) -> bool {
    matches!(service.state, Doing::CrashLooping | Doing::Failed)
}

/// What `services` come to, with what the disk says of one that is down.
fn verdict(services: Option<&[Service]>, because: Option<&str>) -> Verdict {
    let Some(services) = services else {
        return Verdict::Unverified {
            reason: "the container engine did not say how the services are doing".to_owned(),
            remedy: Remedy::new("Check that the container engine runs, then check again"),
        };
    };
    let named = |of: fn(&Service) -> bool| -> Vec<&Service> {
        services.iter().filter(|service| of(service)).collect()
    };
    let fallen = named(down);
    let unwell = named(|service| service.state == Doing::Unhealthy);
    if let Some(first) = fallen.first() {
        return Verdict::Fail(fallen_over(first, &fallen, because));
    }
    if let Some(first) = unwell.first() {
        return Verdict::Warn(
            Problem::new(
                SERVICE_UNWELL,
                format!("{}: running, and its own check fails", names(&unwell)),
                "What it does may not be happening, although it runs.",
                logs(first),
            )
            .in_state(State::Guided),
        );
    }
    if !services.iter().any(|service| service.state.stoppable()) {
        return Verdict::Skipped {
            reason: "nothing of the stack is running".to_owned(),
        };
    }
    Verdict::Pass { note: None }
}

/// The problem of the `fallen` services, `first` the one whose words are pointed to.
fn fallen_over(first: &Service, fallen: &[&Service], because: Option<&str>) -> Problem {
    let how: Vec<String> = fallen
        .iter()
        .map(|service| {
            let how = if service.state == Doing::CrashLooping {
                "keeps restarting"
            } else {
                "failed and is not running"
            };
            format!("{} {how}", service.name)
        })
        .collect();
    let mut meaning = "What it does is not happening while it is down.".to_owned();
    if let Some(because) = because {
        meaning = format!("{meaning} The disk may be why: {because}.");
    }
    Problem::new(SERVICE_DOWN, how.join("; "), meaning, logs(first)).in_state(State::Guided)
}

/// The names of `services`, as an operator reads them.
fn names(services: &[&Service]) -> String {
    let names: Vec<&str> = services.iter().map(|one| one.name.as_str()).collect();
    names.join(", ")
}

/// Where the last words of `service` are read.
fn logs(service: &Service) -> Remedy {
    Remedy::new("Read what it last said").with_detail(format!("lemonfiber logs {}", service.id))
}

#[cfg(test)]
mod tests;
