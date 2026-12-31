//! The copy a restore makes of its archive, complete beside what it is to replace: each
//! service's own directories unpacked by the engine, and lemonfiber's own files here.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;

use crate::app::targets::layout;
use crate::app::Ctx;
use crate::archive::{Beside, Vault};
use crate::backup::run::copied::service;
use crate::backup::run::Named;
use crate::backup::{returning, Area, Grounds};
use crate::copying::Meter;
use crate::error::Problem;
use crate::held::entries::Tree;
use crate::held::switching::Place;
use crate::held::{deleted, measured, stage, Directory, Service, Staged};
use crate::ports::docker::Owner;

use super::refusals::{not_switched, unreturned};
use super::refused::unread;

/// What the container that empties what a restore leaves is called by, beside the services.
const RESTORED: &str = "restored";

/// What a restore that was cut off had replaced, which nobody deletes but the operator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "KeptAside")]
pub struct Earlier {
    /// Where it is.
    pub at: PathBuf,
    /// The bytes it takes, where they could be counted.
    pub bytes: Option<u64>,
}

/// The copy, once all of the archive was read and unpacked.
#[derive(Default, Debug)]
pub(super) struct Copy {
    services: Vec<Staged>,
    beside: Beside,
}

/// Unpack what the archive at `from` holds of `areas` beside what it is to replace on
/// `grounds`, reading all of it before any of it is handed to the engine.
///
/// # Errors
///
/// Returns the refusal where the archive cannot be read or holds an entry that may not be
/// written, and where something could not be unpacked. Nothing it staged is left then.
pub(super) async fn copied(
    ctx: &Ctx,
    vault: &dyn Vault,
    from: &Path,
    (grounds, areas): (&Grounds, &[Area]),
    meter: Arc<dyn Meter>,
) -> Result<Copy, Box<Problem>> {
    let (engine, time) = (ctx.seams.trees.as_ref(), ctx.stamp().seconds());
    let project = &ctx.settings.project;
    let _ = engine.swept(project).await;
    let beside = vault
        .staged(from, areas, time, Arc::clone(&meter))
        .await
        .map_err(|fault| unread(&fault))?;
    let opening = vault.opening(from);
    let mut copy = Copy {
        services: Vec::new(),
        beside,
    };
    let record = layout(ctx).map(|paths| paths.switching());
    for name in copy.beside.served.clone() {
        let whose = service(project, &returning(grounds, &name), record.as_deref());
        match stage(engine, &whose, &opening, time, Arc::clone(&meter)).await {
            Ok(staged) => copy.services.push(staged),
            Err(why) => {
                copy.let_go(ctx).await;
                return Err(Box::new(unreturned(&name, &why)));
            }
        }
    }
    Ok(copy)
}

impl Copy {
    /// Each service it puts back files of.
    pub(super) fn served(&self) -> Vec<String> {
        self.beside.served.iter().cloned().collect()
    }

    /// Every place of it in the order they are switched in, lemonfiber's configuration last.
    pub(super) fn places(&self) -> Vec<Place> {
        self.services
            .iter()
            .flat_map(|staged| &staged.service.directories)
            .map(|directory| directory.place.clone())
            .chain(self.beside.places.iter().cloned())
            .collect()
    }

    /// Where the copy of lemonfiber's configuration directory `config` is, made where it holds
    /// none of it, with what a restore that was cut off left there put right first.
    ///
    /// # Errors
    ///
    /// Returns the refusal where it could not be made.
    pub(super) fn configuration(
        &mut self,
        config: &Path,
        time: u64,
    ) -> Result<PathBuf, Box<Problem>> {
        let place = Place::merged(config.to_path_buf());
        let staged = place.staged();
        if self.beside.places.contains(&place) {
            return Ok(staged);
        }
        let refused = |why: std::io::Error| Box::new(not_switched(config, &why));
        let left = Place::found(std::slice::from_ref(&place), time).map_err(refused)?;
        self.beside.earlier.extend(left.kept);
        self.beside.discarded.extend(left.discarded);
        lemonfiber_platform::fs::private_directory(&staged, true).map_err(refused)?;
        self.beside.places.push(place);
        Ok(staged)
    }

    /// Each directory of lemonfiber's own it holds something of, with where that is staged.
    pub(super) fn ours(&self) -> Vec<(PathBuf, PathBuf)> {
        self.beside
            .places
            .iter()
            .map(|place| (place.at().to_path_buf(), place.staged()))
            .collect()
    }

    /// Whether it holds a directory of the service `name`.
    pub(super) fn serves(&self, name: &str) -> bool {
        self.services
            .iter()
            .any(|staged| staged.service.owner.service == name)
    }

    /// Each file of a service that had a set-user or set-group bit, which it lost.
    pub(super) fn raised(&self) -> Vec<Named> {
        let raised = |staged: &Staged| Named {
            service: staged.service.owner.service.clone(),
            paths: staged
                .kept
                .entries
                .iter()
                .filter(|entry| entry.is_raised())
                .map(|entry| entry.name.clone())
                .collect(),
        };
        let mut named: Vec<Named> = self.services.iter().map(raised).collect();
        named.retain(|one| !one.paths.is_empty());
        named
    }

    /// What a restore that was cut off had replaced, with what it takes.
    pub(super) async fn earlier(&self, ctx: &Ctx) -> Vec<Earlier> {
        let kept = self.services.iter().flat_map(|staged| &staged.earlier);
        let mut earlier = Vec::new();
        for at in kept.chain(&self.beside.earlier) {
            earlier.push(Earlier {
                at: at.clone(),
                bytes: weight(ctx, at).await,
            });
        }
        earlier
    }

    /// What nothing needs any more that a restore which was cut off left.
    pub(super) fn discarded(&self) -> Vec<PathBuf> {
        self.services
            .iter()
            .flat_map(|staged| &staged.discarded)
            .chain(&self.beside.discarded)
            .cloned()
            .collect()
    }

    /// Take the copy away again, nothing having been replaced.
    pub(super) async fn let_go(&self, ctx: &Ctx) {
        let staged = self.places().iter().map(Place::staged).collect();
        emptied(ctx, staged).await;
    }
}

/// Delete each of `paths`, whoever owns what is in it, and answer those that still stand.
pub(super) async fn emptied(ctx: &Ctx, paths: Vec<PathBuf>) -> Vec<PathBuf> {
    deleted(ctx.seams.trees.as_ref(), &whose(ctx), paths).await
}

/// What the engine is asked under for what is of no one service.
fn whose(ctx: &Ctx) -> Owner {
    Owner {
        project: ctx.settings.project.clone(),
        service: RESTORED.to_owned(),
    }
}

/// The bytes the directory at `at` takes, whoever owns what is in it, where the engine says.
async fn weight(ctx: &Ctx, at: &Path) -> Option<u64> {
    let kept = Service {
        owner: whose(ctx),
        directories: vec![Directory {
            place: Place::new(at.to_path_buf()),
            tree: Tree {
                kept_as: PathBuf::from(RESTORED),
                left_out: Vec::new(),
            },
        }],
    };
    let weighed = measured(ctx.seams.trees.as_ref(), &kept).await;
    weighed.ok().map(|weighed| weighed.taken.bytes())
}

#[cfg(test)]
mod tests;
