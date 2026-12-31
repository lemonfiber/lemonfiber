//! The parts the bundle installs that this stack still runs as its own service, each a move
//! in place on offer where the service has run on this machine; and the plugins installed at
//! another copy than the one this build pins, each an update of it on offer.

use std::path::PathBuf;

use async_trait::async_trait;
use lemonfiber_bundled::{Pinned, Stage, PINNED};
use lemonfiber_manifest::{Manifest, Service};
use schemars::JsonSchema;
use serde::Serialize;

use crate::app::Ctx;
use crate::doctor::moving::Offers;
use crate::error::Problem;
use crate::plugin::Installed;

/// What an update of the stack brings to the copy this build pins: a part taking the place
/// of the stack's own service of its id, or, where [`Self::from`] says so, a plugin
/// installed at another copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MoveOffered {
    /// The plugin the bundle installs.
    pub plugin: String,
    /// The stack's own service it would take the place of, under the same container name,
    /// configuration directory, data and names; for a plugin installed already, its first
    /// service.
    pub service: String,
    /// The version installed, where the plugin is installed at another copy than the one
    /// this build pins and is updated rather than moved in place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The lemonfiber release the installed copy came with, where one pinned it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shipped_in: Option<String>,
    /// Why the installed copy is not trusted any more, where it was withdrawn: it is handed
    /// no credential until it is updated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn: Option<String>,
    /// Each service the update moves to another version of what it runs, with what taking
    /// that step means, where an update read it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<crate::update::Change>,
    /// Each service of its own that taking it stops, running or not: after an update's backup,
    /// once more until the new copy runs. Empty where an update did not read it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interrupts: Vec<String>,
    /// The part's adapter that writes the configuration the service reads, where one does:
    /// it runs only once the move is taken, so until then the service starts without what
    /// that configuration holds, the credentials it reaches other services with included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub configured_by: Option<String>,
    /// Every service its install has take a privileged shape, with what the shape gives,
    /// where an update read its install.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taking: Vec<crate::plugin::Taking>,
    /// Every approval its install's reading lists, each given apart from the offer, where
    /// an update read its install.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub approvals: Vec<String>,
}

/// Every part `pinned` installs whose plugin is not among `installed` while `stack` still
/// runs a service of its id that `ran` says has run on this machine.
#[must_use]
pub fn offered(
    pinned: &[Pinned],
    stack: &[Service],
    installed: &[Installed],
    ran: &Ran,
) -> Vec<MoveOffered> {
    uninstalled(pinned, installed)
        .into_iter()
        .filter(|one| {
            stack
                .iter()
                .any(|service| service.id == one.first_party.plugin)
        })
        .filter(|one| ran.has_run(one.first_party.plugin))
        .map(|one| MoveOffered {
            taking: Vec::new(),
            approvals: Vec::new(),
            plugin: one.first_party.plugin.to_owned(),
            service: one.first_party.plugin.to_owned(),
            from: None,
            shipped_in: None,
            withdrawn: None,
            changes: Vec::new(),
            interrupts: Vec::new(),
            configured_by: configuring(one.copy, one.first_party.plugin),
        })
        .collect()
}

/// Every plugin of `installed` this build pins at another copy, each an update on offer.
fn behind(installed: &[Installed]) -> impl Iterator<Item = MoveOffered> + '_ {
    installed.iter().filter_map(|one| {
        let behind = crate::plugin::first_party::behind(one)?;
        Some(MoveOffered {
            plugin: one.plugin.clone(),
            service: one
                .services
                .iter()
                .find(|placed| placed.service == one.plugin)
                .or_else(|| one.services.first())
                .map_or_else(|| one.plugin.clone(), |placed| placed.service.clone()),
            from: Some(one.version.clone()),
            shipped_in: behind.release.map(str::to_owned),
            withdrawn: behind.withdrawn.map(str::to_owned),
            changes: Vec::new(),
            interrupts: Vec::new(),
            configured_by: None,
            taking: Vec::new(),
            approvals: Vec::new(),
        })
    })
}

/// Every part `pinned` installs whose plugin is not among `installed`.
pub(crate) fn uninstalled<'a>(pinned: &'a [Pinned], installed: &[Installed]) -> Vec<&'a Pinned> {
    pinned
        .iter()
        .filter(|one| one.stage == Some(Stage::Installed))
        .filter(|one| {
            !installed
                .iter()
                .any(|held| held.plugin == one.first_party.plugin)
        })
        .collect()
}

/// What says whether the stack's own service of an id has run on this machine: the
/// configuration directories beneath the stack, and every container the engine holds
/// for the project.
#[derive(Debug, Clone, Default)]
pub struct Ran {
    /// Where the stack is written, where it is.
    stack: Option<PathBuf>,
    /// The service of every container the engine holds for the project.
    containers: Vec<String>,
}

impl Ran {
    /// What `stack` and the engine's `containers` say has run.
    #[must_use]
    pub fn of(stack: Option<PathBuf>, containers: Vec<String>) -> Self {
        Self { stack, containers }
    }

    /// What this machine says has run: nothing the engine holds where it cannot be asked.
    pub(crate) async fn here(ctx: &Ctx) -> Self {
        let containers = ctx
            .seams
            .engine
            .list(&ctx.settings.project)
            .await
            .map(|held| held.into_iter().map(|one| one.service).collect())
            .unwrap_or_default();
        Self::of(crate::app::project::directory(ctx), containers)
    }

    /// Whether the stack's own service `service` has run here: its configuration
    /// directory beneath the stack holds anything, or the engine holds a container for it.
    #[must_use]
    pub fn has_run(&self, service: &str) -> bool {
        self.containers.iter().any(|held| held == service)
            || self.stack.as_deref().is_some_and(|stack| {
                std::fs::read_dir(crate::plugin::configuration(stack, service))
                    .is_ok_and(|mut entries| entries.next().is_some())
            })
    }
}

/// The service of the manifest `copy` that fronts `service` and shares its configuration
/// directory, where one does.
fn configuring(copy: &str, service: &str) -> Option<String> {
    lemonfiber_plugin::Manifest::from_toml(copy)
        .ok()?
        .services
        .into_iter()
        .find(|one| one.fronts.as_deref() == Some(service) && one.shares_config.is_some())
        .map(|one| one.id)
}

/// The step to another version an update has on offer for the service `asked` stands in front
/// of, or for `asked` itself where it fronts none: nothing where no plugin of this build's brings
/// it, this build ships no other version of it, or the step is one no update takes.
pub(crate) fn step_on_offer(ctx: &Ctx, asked: &str) -> Option<crate::update::Change> {
    let register = super::read_or_empty(ctx);
    let named = |one: &&Installed| one.services.iter().any(|placed| placed.service == asked);
    let installed = register.installed().iter().find(named)?;
    let of = |service: &str| installed.services.iter().find(|one| one.service == service);
    let service = of(asked)?.fronts.as_deref().unwrap_or(asked);
    let ours = super::embedding::pinned(&installed.plugin)?;
    let shipped = lemonfiber_plugin::Manifest::from_toml(ours.copy).ok()?;
    let shipped = shipped.services.iter().find(|one| one.id == service)?;
    crate::update::change(service, &of(service)?.tag, &shipped.tag).filter(|step| !step.refused)
}

/// The moves on offer on this machine, against the stack `manifest` declares: nothing
/// where its record of what is installed cannot be read, since a move offered over a
/// plugin already installed would be one nothing can take.
///
/// lemonfiber's own guards are not among them: they move with the next act that keeps
/// the stack running ([`super::guarding`]), never with an update's yes. One installed at
/// another copy whose capability the operator gave to another filler is, since no such act
/// updates it.
pub(crate) async fn on_offer(ctx: &Ctx, manifest: &Manifest) -> Vec<MoveOffered> {
    let left = super::guarding::given_away(ctx, manifest);
    all_on_offer(ctx, manifest)
        .await
        .into_iter()
        .filter(|offered| {
            !super::guarding::guards(&offered.plugin)
                || (offered.from.is_some() && left.contains(&offered.plugin.as_str()))
        })
        .collect()
}

/// Every move on offer on this machine against `manifest`, the guards' included.
pub(crate) async fn all_on_offer(ctx: &Ctx, manifest: &Manifest) -> Vec<MoveOffered> {
    here(ctx, &manifest.services).await.unwrap_or_default()
}

/// The moves on offer on this machine against `services`, or why its record of what is
/// installed cannot be read.
async fn here(ctx: &Ctx, services: &[Service]) -> Result<Vec<MoveOffered>, Box<Problem>> {
    let register = super::read(ctx)?;
    let ran = Ran::here(ctx).await;
    let mut every = offered(PINNED, services, register.installed(), &ran);
    every.extend(behind(register.installed()));
    Ok(every)
}

/// This machine's moves on offer against a stack's services, read each time it is asked.
pub(crate) struct Offering {
    /// Where the record of what is installed is read.
    ctx: Ctx,
    /// The services the stack declares.
    services: Vec<Service>,
}

impl Offering {
    /// The moves on offer against what `manifest` declares, read through `ctx`.
    #[must_use]
    pub(crate) fn of(ctx: &Ctx, manifest: &Manifest) -> Self {
        Self {
            ctx: ctx.clone(),
            services: manifest.services.clone(),
        }
    }
}

#[async_trait]
impl Offers for Offering {
    async fn moves(&self) -> Result<Vec<MoveOffered>, ()> {
        here(&self.ctx, &self.services).await.map_err(|_| ())
    }
}

#[cfg(test)]
mod tests;
