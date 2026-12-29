//! What a restore did to the keys the core made its services: each one dropped with lemonfiber's
//! own configuration, and each a service restored alone came back with that was replaced since.

use std::path::Path;

use lemonfiber_contract::adapter::EVENTS_KEY_FILE;
use serde::Serialize;

use crate::app::plugins::granting::keys::{asking, described, said};
use crate::app::Ctx;
use crate::credential::{CoreKey, Opens};
use crate::error::{Diagnose as _, Problem};
use crate::plugin::Placed;
use crate::ports::digest::sha256;
use crate::ports::filesystem::Beneath;

/// What became of a key the core made a service, once a restore put something back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RestoredCoreKey")]
pub struct CoreKeySettled {
    /// The key, by whom it was made for, what it opened and what gives its service another.
    pub key: CoreKey,
    /// What became of it.
    pub became: Became,
    /// Why it cannot be told, where it cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// What became of a key the core made a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "RestoredCoreKeyBecame")]
pub enum Became {
    /// It was dropped, with the restore of lemonfiber's own configuration or between the backup and
    /// the restore of its service alone, and opens nothing.
    Dropped,
    /// lemonfiber answers to another made since the backup, which its service came back without.
    Replaced,
    /// Its service may have come back with one that was replaced since, which cannot be told.
    Untold,
}

/// What a restore says of the keys the core made its services.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Settled {
    /// Each of them it did something to, or may have.
    pub(super) keys: Vec<CoreKeySettled>,
    /// Why some may be missing from `keys`.
    pub(super) unread: Option<String>,
}

impl Settled {
    /// Each of `services` whose key a restore dropped, as what it put back now has them, beside
    /// why some of them could not be `unread`.
    pub(super) async fn dropped(
        ctx: &Ctx,
        services: Vec<(String, Opens)>,
        mut unread: Vec<String>,
    ) -> Self {
        let names: Vec<String> = services
            .iter()
            .map(|(service, _)| service.clone())
            .collect();
        let keys = if services.is_empty() {
            Vec::new()
        } else {
            match described(ctx, services).await {
                Ok(keys) => keys,
                Err(problem) => {
                    unread.push(format!(
                        "what gives {} a new key could not be read: {}",
                        names.join(", "),
                        said(*problem)
                    ));
                    Vec::new()
                }
            }
        };
        Self {
            keys: keys
                .into_iter()
                .map(|key| CoreKeySettled {
                    key,
                    became: Became::Dropped,
                    why: None,
                })
                .collect(),
            unread: (!unread.is_empty()).then(|| unread.join("; ")),
        }
    }

    /// Each key the service `named`, restored alone, came back with that was replaced since, or of
    /// which that cannot be told.
    pub(super) async fn replaced(ctx: &Ctx, named: &str) -> Self {
        match compared(ctx, named).await {
            Ok(keys) => Self { keys, unread: None },
            Err(problem) => Self {
                keys: Vec::new(),
                unread: Some(said(*problem)),
            },
        }
    }

    /// What a refusal of a restore that overwrote something says of them.
    pub(super) fn said(&self) -> Vec<String> {
        self.keys
            .iter()
            .map(|one| {
                format!(
                    "the key of {} was dropped, so it cannot {}, and {}",
                    one.key.service,
                    one.key.purpose(),
                    one.key.renewal()
                )
            })
            .chain(
                self.unread
                    .iter()
                    .map(|why| format!("which services lost a key cannot all be told: {why}")),
            )
            .collect()
    }
}

/// A service, what its key opens, what became of that key, and why it cannot be told.
type Found = (String, Opens, Became, Option<String>);

/// Why a renderer's key cannot be compared.
const KEPT_BY_IT: &str = "it keeps that key where lemonfiber does not read it";

/// Each key the service `named`, restored alone, holds that may open nothing any more, with what
/// gives that service another.
///
/// # Errors
///
/// Where the record of what is installed cannot be read.
async fn compared(ctx: &Ctx, named: &str) -> Result<Vec<CoreKeySettled>, Box<Problem>> {
    let found = replaced(ctx, named)?;
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let services: Vec<(String, Opens)> = found
        .iter()
        .map(|(service, opens, _, _)| (service.clone(), *opens))
        .collect();
    let keys = described(ctx, services).await?;
    Ok(keys
        .into_iter()
        .zip(found)
        .map(|(key, (_, _, became, why))| CoreKeySettled { key, became, why })
        .collect())
}

/// Each key the service `named`, restored alone, holds that may open nothing any more.
///
/// # Errors
///
/// Where the record of what is installed cannot be read.
fn replaced(ctx: &Ctx, named: &str) -> Result<Vec<Found>, Box<Problem>> {
    let register = crate::app::plugins::read(ctx)?;
    let project = crate::app::project::directory(ctx).unwrap_or_default();
    let mut found = Vec::new();
    for one in register.installed() {
        for (service, opens) in asking(one) {
            let placed = one.services.iter().find(|placed| placed.service == service);
            let fronted = placed.and_then(|placed| placed.fronts.as_deref());
            let is_its = service == named;
            let became = match opens {
                Opens::Events => placed
                    .filter(|_| is_its)
                    .and_then(|placed| told_with(ctx, placed, &project)),
                Opens::Metrics => (is_its || fronted == Some(named))
                    .then(|| drawn_with(ctx, service))
                    .flatten(),
            };
            found.extend(became.map(|(became, why)| (service.to_owned(), opens, became, why)));
        }
    }
    Ok(found)
}

/// What the key `placed` came back with to tell the core what happened is worth: nothing said
/// where it works, or where the service never had one.
fn told_with(ctx: &Ctx, placed: &Placed, project: &Path) -> Option<(Became, Option<String>)> {
    let untold = |why: String| Some((Became::Untold, Some(why)));
    let keyed = match crate::notify::events::digest_of(ctx, &placed.service) {
        Ok(keyed) => keyed,
        Err(failure) => return untold(said(failure.problem())),
    };
    let within = crate::app::targets::plugin_config_dir(project, placed)?;
    let at = within.join(EVENTS_KEY_FILE);
    let held = match ctx.seams.confined.read(&at, &within) {
        Beneath::Read(text) => Some(sha256(text.trim())),
        Beneath::Absent if matches!(at.symlink_metadata(), Err(why) if why.kind() == std::io::ErrorKind::NotFound) => {
            None
        }
        Beneath::Absent | Beneath::Escaped => {
            return untold(format!("{} could not be read", at.display()))
        }
    };
    if held == keyed {
        return None;
    }
    let became = if keyed.is_some() {
        Became::Replaced
    } else {
        Became::Dropped
    };
    Some((became, None))
}

/// What can be said of the key `service` draws the core's numbers with: nothing where the core
/// made it none.
fn drawn_with(ctx: &Ctx, service: &str) -> Option<(Became, Option<String>)> {
    match crate::automations::renderer_keyed(ctx) {
        Ok(keyed) if keyed.iter().any(|one| one == service) => {
            Some((Became::Untold, Some(KEPT_BY_IT.to_owned())))
        }
        Ok(_) => None,
        Err(failure) => Some((Became::Untold, Some(said(failure.problem())))),
    }
}

#[cfg(test)]
mod tests;
