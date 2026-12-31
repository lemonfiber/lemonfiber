//! Which services refuse the name this machine has now: each told the addresses it answers at
//! while the machine was called something else, and not made again since.

use std::collections::BTreeMap;
use std::path::Path;

use lemonfiber_manifest::container::answering;
use lemonfiber_manifest::Manifest;
use serde::{Deserialize, Serialize};

use super::super::Ctx;
use crate::plugin::Installed;
use crate::settings::Resolved;

/// The file beneath the project directory holding what each service was told whose container
/// is older than the name this machine last called itself.
const TOLD: &str = "machine.told";

/// What a container was told when it was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Told {
    /// The digest of the entry it was made from.
    entry: String,
    /// The addresses it answers at.
    addresses: String,
}

/// A service that refuses the name this machine has now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Misnamed {
    /// The service.
    pub(crate) service: String,
    /// The address it refuses until it is told, as a request names it.
    pub(crate) refused: String,
}

/// The stack and what is installed, with the variable each of their services is told the
/// addresses it answers at in.
struct Marked {
    /// The stack.
    manifest: Manifest,
    /// What is installed.
    installed: Vec<Installed>,
    /// The variable, by service.
    variables: BTreeMap<String, String>,
}

impl Marked {
    /// Every such service `ctx` holds; nothing where there is none, or where this machine
    /// answers to no name.
    fn of(ctx: &Ctx) -> Option<Self> {
        let manifest = ctx.stack.manifest().ok()?;
        let installed = crate::app::plugins::read_or_empty(ctx).installed().to_vec();
        let stack = manifest
            .services
            .iter()
            .map(|service| (&service.id, &service.env));
        let placed = installed
            .iter()
            .flat_map(|one| &one.services)
            .map(|placed| (&placed.service, &placed.fields.env));
        let variables: BTreeMap<String, String> = stack
            .chain(placed)
            .filter_map(|(service, env)| {
                let (variable, _) = answering::marked(env)?;
                Some((service.clone(), variable.to_owned()))
            })
            .collect();
        let named = crate::door::publishes_a_name(ctx.environment);
        (named && !variables.is_empty()).then_some(Self {
            manifest,
            installed,
            variables,
        })
    }

    /// What `project` tells each of them, by service.
    fn told(&self, project: &str) -> BTreeMap<String, String> {
        let project: serde_json::Value = serde_norway::from_str(project).unwrap_or_default();
        self.variables
            .iter()
            .filter_map(|(service, variable)| {
                let entry = project.get("services")?.get(service)?;
                let told = entry.get("environment")?.get(variable)?.as_str()?;
                Some((service.clone(), told.to_owned()))
            })
            .collect()
    }

    /// The project as it is written where this machine calls itself `named`.
    fn under(&self, ctx: &Ctx, named: &str) -> String {
        let resolved = Resolved::of(ctx, Some(&self.manifest), &self.installed).called(named);
        let chosen = crate::app::targets::chosen_fillers(ctx);
        super::generated(&self.manifest, &self.installed, &chosen, &resolved).text
    }
}

/// The digest of the entry each container of the project was made from, by service.
async fn entries(ctx: &Ctx) -> BTreeMap<String, String> {
    ctx.seams
        .engine
        .list(&ctx.settings.project)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|container| Some((container.service, container.entry?)))
        .collect()
}

/// What each container of `entries` was told that the record holds and that was not made again
/// since.
fn older(ctx: &Ctx, entries: &BTreeMap<String, String>) -> BTreeMap<String, Told> {
    let mut record: BTreeMap<String, Told> = super::held_as(ctx, TOLD)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    record.retain(|service, told| entries.get(service) == Some(&told.entry));
    record
}

/// Keep beneath `directory` what each container was told, before the project is written under
/// `named` where it holds another name.
pub(super) async fn before(ctx: &Ctx, directory: &Path, named: &str) {
    if super::machine_name(ctx).unwrap_or_default() == named {
        return;
    }
    let Some((marked, project)) = Marked::of(ctx).zip(super::held(ctx)) else {
        return;
    };
    let entries = entries(ctx).await;
    let written = super::converging::digests(ctx);
    let mut record = older(ctx, &entries);
    for (service, addresses) in marked.told(&project) {
        let made = entries.get(&service);
        if let Some(entry) = made.filter(|entry| written.get(&service) == Some(*entry)) {
            record.entry(service).or_insert_with(|| Told {
                entry: entry.clone(),
                addresses,
            });
        }
    }
    let text = serde_json::to_string(&record).unwrap_or_default();
    let _ = super::fencing::kept(&directory.join(TOLD), &text);
}

/// Each service that refuses the name this machine has now, asked of the machine where a
/// service is told where it answers.
pub(crate) async fn misnamed(ctx: &Ctx) -> Vec<Misnamed> {
    if Marked::of(ctx).is_none() {
        return Vec::new();
    }
    let named = ctx.site.name().await;
    refusing(ctx, named.as_deref()).await
}

/// Each service that refuses `named`, the name this machine has now.
async fn refusing(ctx: &Ctx, named: Option<&str>) -> Vec<Misnamed> {
    let Some(((marked, project), named)) = Marked::of(ctx).zip(super::held(ctx)).zip(named) else {
        return Vec::new();
    };
    let Some(host) = crate::door::called(named, ctx.environment) else {
        return Vec::new();
    };
    let written = marked.told(&project);
    let older = older(ctx, &entries(ctx).await);
    marked
        .told(&marked.under(ctx, named))
        .into_iter()
        .filter_map(|(service, wanted)| {
            let told = older
                .get(&service)
                .map(|told| &told.addresses)
                .or_else(|| written.get(&service))?;
            let refused = answering::entries(&wanted)
                .find(|at| at.rsplit_once(':').is_some_and(|(at, _)| at == host))?;
            let taken = answering::is_anywhere(told)
                || answering::entries(told).any(|address| address == refused);
            (!taken).then(|| Misnamed {
                service,
                refused: refused.to_owned(),
            })
        })
        .collect()
}

/// Each address under `named`, the name this machine has now, that the service there refuses.
pub(crate) async fn untold(ctx: &Ctx, named: Option<&str>) -> Vec<String> {
    let refusing = refusing(ctx, named).await;
    refusing.into_iter().map(|one| one.refused).collect()
}
