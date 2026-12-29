//! Whether each service running inside another's network is up, or still waits for that network
//! to be closed; and whether the network of each VPN guard is closed from its first moment.

use async_trait::async_trait;
use lemonfiber_manifest::Manifest;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::project::{awaiting, guards_alone, guards_here};
use crate::app::Ctx;
use crate::error::codes::stack::{GUARD_ALONE, GUARD_AWAITED};
use crate::error::{Problem, Remedy};
use crate::ports::docker::{Container, Lifecycle};

/// What is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    /// Whether each service inside another's network is up.
    Awaited,
    /// Whether the network of each VPN guard is closed from its first moment.
    Closed,
}

impl Asked {
    /// The name the check and anything answering it share, and the heading an operator reads
    /// it under.
    const fn named(self) -> (&'static str, &'static str) {
        match self {
            Self::Awaited => (
                "services.awaiting-guard",
                "Services waiting for their guard",
            ),
            Self::Closed => (
                "services.guard-closed",
                "VPN guards closed from their first moment",
            ),
        }
    }
}

/// Reads the services inside another's network, or the VPN guards.
pub(crate) struct GuardedCheck {
    /// The machine asked.
    ctx: Ctx,
    /// The stack's manifest.
    manifest: Manifest,
    /// What it is asked.
    asked: Asked,
}

impl GuardedCheck {
    /// The check `asked` of the machine `ctx` is, over the stack `manifest` declares.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx, manifest: Manifest, asked: Asked) -> Self {
        Self {
            ctx,
            manifest,
            asked,
        }
    }

    /// What it finds.
    async fn found(&self) -> Verdict {
        match self.asked {
            Asked::Awaited => self.awaited().await,
            Asked::Closed => self.closed().await,
        }
    }

    /// Whether each service inside another's network is up.
    async fn awaited(&self) -> Verdict {
        let placed = awaiting::inside(&self.ctx);
        if placed.is_empty() {
            return Verdict::Skipped {
                reason: "no service runs in the network of another".to_owned(),
            };
        }
        let project = &self.ctx.settings.project;
        let Ok(containers) = self.ctx.seams.engine.list(project).await else {
            return Verdict::Unverified {
                reason: "the engine did not say what each service does, so whether one waits for \
                         its guard is not known"
                    .to_owned(),
                remedy: Remedy::new("Start the container engine, then check again"),
            };
        };
        let halted = crate::app::engine::halted::load(&self.ctx);
        let named: Vec<String> = placed.iter().map(|(service, _)| service.clone()).collect();
        let waiting = awaiting::waiting(&self.ctx, &named).await;
        let mut waits = Vec::new();
        let mut down = Vec::new();
        for (service, guard) in &placed {
            let held = containers.iter().find(|one| one.service == *service);
            let said = format!("{service} in {guard}'s");
            if waiting.contains(service) && held.is_some_and(up) {
                waits.push(said);
            } else if held.is_some_and(|one| fell(one) && !halted.holds(one)) {
                down.push(said);
            }
        }
        let said: Vec<String> = [("Not started yet", waits), ("Down", down)]
            .into_iter()
            .filter(|(_, services)| !services.is_empty())
            .map(|(what, services)| format!("{what}: {}", services.join(", ")))
            .collect();
        if said.is_empty() {
            return Verdict::Pass { note: None };
        }
        Verdict::Fail(Problem::declared(GUARD_AWAITED, said.join(". ")))
    }

    /// Whether the network of each VPN guard is closed from its first moment.
    async fn closed(&self) -> Verdict {
        if guards_here(&self.ctx, &self.manifest)
            .iter()
            .all(|guard| guard.inside.is_empty())
        {
            return Verdict::Skipped {
                reason: "no service runs in the network of a VPN guard".to_owned(),
            };
        }
        let alone = guards_alone(&self.ctx, &self.manifest).await;
        if alone.is_empty() {
            return Verdict::Pass { note: None };
        }
        Verdict::Warn(Problem::declared(GUARD_ALONE, alone.join(". ")))
    }
}

/// Whether the engine keeps `container` going.
const fn up(container: &Container) -> bool {
    matches!(
        container.lifecycle,
        Lifecycle::Running | Lifecycle::Restarting
    )
}

/// Whether `container` stopped with an error, or was never started.
const fn fell(container: &Container) -> bool {
    match container.lifecycle {
        Lifecycle::Created => true,
        Lifecycle::Exited | Lifecycle::Dead => !matches!(container.exit, Some(0) | None),
        _ => false,
    }
}

#[async_trait]
impl Check for GuardedCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        let (check, title) = self.asked.named();
        let verdict = self.found().await;
        vec![Finding::in_category(
            Category::Services,
            check,
            title,
            verdict,
        )]
    }

    fn reports(&self) -> Option<Reported> {
        Some(Reported {
            check: self.asked.named().0.to_owned(),
            service: None,
            origin: crate::origin::Origin::Bundled,
        })
    }
}

#[cfg(test)]
mod tests;
