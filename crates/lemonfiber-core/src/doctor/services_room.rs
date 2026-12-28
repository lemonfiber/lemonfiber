//! Whether there is room left on the disk the services keep their configuration and
//! databases on.
//!
//! Many machines keep the films elsewhere, so the disk the films are on says nothing of this
//! one. It is judged by the same floors. Where both are one disk, what is low there is said
//! once, as the films' disk; what stops a service from starting again is said here either way.

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::app::Ctx;
use crate::bytes::humanize;
use crate::error::codes::storage::{SERVICES_SPACE_CRITICAL, SERVICES_SPACE_LOW};
use crate::error::{Problem, Remedy, State};
use crate::space::{Level, Role, Volume};

/// The name this check and anything answering it share.
const CHECK: &str = "storage.services-space";

/// The heading an operator reads this under.
const TITLE: &str = "Free space for the services' own files";

/// Judges the volume the services keep their own files on.
pub(crate) struct ServicesRoomCheck {
    /// The machine measured.
    ctx: Ctx,
}

impl ServicesRoomCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for ServicesRoomCheck {
    fn category(&self) -> Category {
        Category::Storage
    }

    async fn run(&self) -> Vec<Finding> {
        let volumes = crate::space::run::volumes(&self.ctx).await;
        vec![Finding::in_category(
            Category::Storage,
            CHECK,
            TITLE,
            verdict(&volumes),
        )]
    }
}

/// What the measured `volumes` come to for the services.
fn verdict(volumes: &[Volume]) -> Verdict {
    let of = |role: Role| volumes.iter().find(|volume| volume.role == role);
    let Some(services) = of(Role::Services) else {
        return Verdict::Skipped {
            reason: "the services keep no files on this machine yet".to_owned(),
        };
    };
    let Some(free) = services.free else {
        return Verdict::Unverified {
            reason: format!("how much is free at {} could not be read", services.at),
            remedy: Remedy::new("Check that disk is connected, then check again"),
        };
    };
    let is_shared = of(Role::Data).is_some_and(|data| data.shares_with(services));
    match services.level {
        Level::Critical | Level::Exhausted => Verdict::Fail(critical(services, free)),
        Level::Warning if !is_shared => Verdict::Warn(low(services, free)),
        _ => Verdict::Pass {
            note: Some(format!("{} free at {}", humanize(free), services.at)),
        },
    }
}

/// The disk is low, and nothing has stopped yet.
fn low(services: &Volume, free: u64) -> Problem {
    Problem::new(
        SERVICES_SPACE_LOW,
        format!(
            "Only {} left on the disk the services keep their own files on",
            humanize(free)
        ),
        format!(
            "They keep their configuration and databases at {}. As this disk fills, a service \
             stops starting again before its database stops being written.",
            services.at
        ),
        room(),
    )
    .in_state(State::Guided)
}

/// So little is left that a service may not start again.
fn critical(services: &Volume, free: u64) -> Problem {
    Problem::new(
        SERVICES_SPACE_CRITICAL,
        format!(
            "Only {} left for the services' own files: a service that restarts may not come back",
            humanize(free)
        ),
        format!(
            "They keep their configuration and databases at {}. What runs goes on running. A \
             service that asks for free space as it starts, as a media server does, stays away \
             after its next restart or update, until there is room again. Nothing of it is lost.",
            services.at
        ),
        room(),
    )
    .in_state(State::Guided)
}

/// What gives the services room.
fn room() -> Remedy {
    Remedy::new(
        "Free a few gigabytes on that disk before anything is restarted or updated; this shows \
         what is on each",
    )
    .with_detail("lemonfiber space")
}

#[cfg(test)]
mod tests;
