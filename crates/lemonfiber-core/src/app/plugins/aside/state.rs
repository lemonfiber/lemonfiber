//! What one service of a plugin keeps, copied out to the version kept aside and put back.
//!
//! The one place a service's own directories are copied for it: its configuration
//! directory, but what it rebuilds and the credentials an adapter reads its upstream's
//! with, which are written again from the secret store; and its mount tree. A tree that
//! holds no file, or is not there, is copied into no archive, and what is there in its place
//! when the rest comes back goes.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_contract::adapter::UPSTREAM_FILE;

use crate::app::Ctx;
use crate::backup::{Item, Plan, Scope};
use crate::copying::{Meter, Starting, What};
use crate::error::Problem;
use crate::instant::Instant;
use crate::plugin::{configuration, mount_tree, Placed};
use crate::project::entry::{CONFIGURATION_TREE, MOUNT_TREE};

/// Copy what `placed` keeps beneath `stack` into an archive at `into`, taken at `stamp`: each
/// of its trees that held a file, with no archive made where none did.
///
/// # Errors
///
/// Where this run has nowhere to keep it, there is no room for it, or any of it could not
/// be read or written.
pub(super) async fn out(
    ctx: &Ctx,
    stack: &Path,
    placed: &Placed,
    (into, stamp): (&Path, Instant),
) -> Result<Vec<String>, Box<Problem>> {
    let service = placed.service.as_str();
    let declared: Vec<(String, String)> = placed
        .fields
        .rebuilt
        .iter()
        .map(|path| (service.to_owned(), path.clone()))
        .collect();
    let mut left_out = crate::backup::rebuilt(service, &declared);
    left_out.push(PathBuf::from(UPSTREAM_FILE));
    let plan = Plan {
        scope: scoped(service),
        items: vec![
            Item {
                source: configuration(stack, service),
                archive_path: within(CONFIGURATION_TREE, service),
                label: format!("{service} configuration"),
                left_out,
            },
            Item {
                source: mount_tree(stack, service),
                archive_path: within(MOUNT_TREE, service),
                label: format!("{service} further files"),
                left_out: Vec::new(),
            },
        ],
        services: Vec::new(),
        sensitive: true,
        parts: Vec::new(),
        unproven: false,
    };
    let held = crate::backup::run::set_aside(ctx, plan, into, stamp).await?;
    Ok([CONFIGURATION_TREE, MOUNT_TREE]
        .into_iter()
        .filter(|tree| held.contains(&within(tree, service)))
        .map(ToOwned::to_owned)
        .collect())
}

/// Put what `service` kept, whose trees `held` are copied into the archive at `from`, back
/// beneath `stack` in place of what is there, with any other tree of it taken away.
///
/// # Errors
///
/// Why it could not be.
pub(super) async fn back(
    ctx: &Ctx,
    stack: &Path,
    (service, held): (&str, &[String]),
    from: &Path,
) -> Result<(), String> {
    if !held.is_empty() {
        unpacked(ctx, stack, (service, held), from).await?;
    }
    let others = [CONFIGURATION_TREE, MOUNT_TREE]
        .into_iter()
        .filter(|tree| !held.iter().any(|one| one == tree));
    for tree in others {
        let at = stack.join(tree).join(service);
        super::gone(&at).map_err(|why| format!("{}: {why}", at.display()))?;
    }
    Ok(())
}

/// Put the trees `held` of `service` in the archive at `from` in place of what is there.
///
/// # Errors
///
/// Why they could not be.
async fn unpacked(
    ctx: &Ctx,
    stack: &Path,
    (service, held): (&str, &[String]),
    from: &Path,
) -> Result<(), String> {
    let archives = ctx
        .archives
        .as_ref()
        .ok_or("this run has nowhere it keeps archives")?;
    let targets: Vec<(String, PathBuf)> = held
        .iter()
        .map(|tree| (within(tree, service), stack.join(tree)))
        .collect();
    let parts = targets
        .iter()
        .map(|(area, _)| (area.clone(), format!("{service} configuration")))
        .collect();
    let meter = Starting::of(ctx).begin(What::Restore, scoped(service), 0, parts);
    archives
        .vault
        .extract(from, &targets, meter as Arc<dyn Meter>)
        .await
        .map_err(|fault| fault.message)
}

/// What a copy of `service` alone is of.
fn scoped(service: &str) -> Scope {
    Scope::Service {
        name: service.to_owned(),
    }
}

/// Where what `service` keeps beneath `tree` lies inside its archive.
fn within(tree: &str, service: &str) -> String {
    format!("{tree}/{service}")
}
