//! Putting a credential entered by hand in force: what reads it stops, the value is written, and
//! what stopped starts again on it.

use crate::app::Ctx;
use crate::credential::{Propagation, Reach};
use crate::error::Problem;
use crate::settings::{paused, resumed, starting, unknowing, unrisen, unseen};

/// What reads a credential about to be entered over the one held.
pub(super) struct Readers {
    /// Every service whose secrets file reads it.
    services: Vec<String>,
    /// Each of them running, and each running inside the network of one, or why what runs
    /// could not be read.
    running: Result<Vec<String>, String>,
    /// Whether it is one a service is reached with, entered over one that is held.
    replaces: bool,
    /// Why one of those running could not start again, where the data location it mounts is not
    /// there.
    away: Option<String>,
}

impl Readers {
    /// What reads `key`: nothing where it names no credential.
    ///
    /// # Errors
    ///
    /// Where the record of what is installed cannot be read.
    pub(super) async fn of(ctx: &Ctx, key: &str) -> Result<Self, Box<Problem>> {
        let services = if crate::settings::legacy::held_as(key).is_some() {
            crate::settings::run::readers_of(ctx, &crate::settings::files::holding_of(key))?
        } else {
            Vec::new()
        };
        let replaces = crate::settings::legacy::of_a_service(key)
            && crate::app::targets::stored_secret(ctx, key).is_some();
        let running = if services.is_empty() && !replaces {
            Ok(Vec::new())
        } else {
            crate::app::project::running_with_insiders(ctx, &services).await
        };
        let standing = running.as_deref().unwrap_or_default();
        let away = crate::app::engine::grounded::would(ctx, standing).await;
        Ok(Self {
            services,
            away: away.err().map(|refused| refused.summary),
            running,
            replaces,
        })
    }

    /// Why it may not be entered: what reads it could not start again, or it is one a service is
    /// reached with, and what still runs on the one held could not be read.
    pub(super) fn refusal(&self) -> Option<String> {
        if let Some(away) = &self.away {
            return Some(format!(
                "{away}, so what reads it could not start again; connect the drive or name the \
                 location again, then enter it again"
            ));
        }
        let unread = self.running.as_ref().err().filter(|_| self.replaces)?;
        Some(format!(
            "{unread}, so what still runs on the value in force cannot be told; start the \
             container engine and enter it again"
        ))
    }

    /// What entering it would do to what reads it, where it would do anything.
    pub(super) fn said(&self) -> Option<String> {
        match &self.running {
            Ok(running) if running.is_empty() => None,
            Ok(running) => Some(format!(
                "Entering it stops {} while it is written, then starts them again.",
                running.join(", ")
            )),
            Err(why) => Some(format!(
                "Nothing that reads it would be restarted: {}.",
                unknowing(&self.services, why)
            )),
        }
    }

    /// Stop what runs on the value held, for `key` to be written, saying so first.
    ///
    /// # Errors
    ///
    /// Why it would not stop, with what did stop started again.
    pub(super) async fn stopped(&self, ctx: &Ctx, key: &str) -> Result<(), String> {
        let Some(running) = self.standing() else {
            return Ok(());
        };
        ctx.narrator
            .say(&format!(
                "entering {key} stops {} while it is written",
                running.join(", ")
            ))
            .await;
        let Err(why) = paused(ctx, running).await else {
            return Ok(());
        };
        let down = resumed(ctx, running, running).await;
        Err(std::iter::once(why)
            .chain(
                down.iter()
                    .map(|(service, why)| format!("{service}: {}", unrisen(service, why))),
            )
            .collect::<Vec<_>>()
            .join("; "))
    }

    /// Start again what [`Self::stopped`] stopped, and say of each service that reads the
    /// value how far it got, with every other that did not come up.
    pub(super) async fn started(&self, ctx: &Ctx) -> Vec<Propagation> {
        let down = match self.standing() {
            Some(running) => resumed(ctx, running, running).await,
            None => Vec::new(),
        };
        let fell = |service: &String| down.iter().find(|(one, _)| one == service);
        let reached = self
            .services
            .iter()
            .map(|service| match (&self.running, fell(service)) {
                (Err(why), _) => Propagation::failed(service, &unseen(service, why)),
                (Ok(_), Some((_, why))) => Propagation::failed(service, &unrisen(service, why)),
                (Ok(running), None) if running.contains(service) => Propagation::updated(service),
                (Ok(_), None) => Propagation::pending(service, &starting(service)),
            });
        let beside = down
            .iter()
            .filter(|(service, _)| !self.services.contains(service))
            .map(|(service, why)| Propagation::failed(service, &unrisen(service, why)));
        reached.chain(beside).collect()
    }

    /// What runs on the value held, where that is known and anything does.
    fn standing(&self) -> Option<&[String]> {
        self.running
            .as_deref()
            .ok()
            .filter(|running| !running.is_empty())
    }
}

/// `refused`, a value that was not written, with each of `consumers` that did not come up again
/// said beneath it.
pub(super) fn beneath(refused: Problem, consumers: &[Propagation]) -> Problem {
    let down = consumers.iter().filter_map(|one| match &one.reach {
        Reach::Failed { detail } => Some(format!("{}: {detail}", one.consumer)),
        Reach::Updated | Reach::Pending { .. } => None,
    });
    let down: Vec<String> = down.collect();
    if down.is_empty() {
        return refused;
    }
    let said: Vec<String> = refused.detail.iter().cloned().chain(down).collect();
    refused.with_detail(said.join("; "))
}
