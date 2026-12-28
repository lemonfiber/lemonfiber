//! What one service of a plugin keeps, copied out to the version kept aside and put back.
//!
//! The one place a service's own directories are copied for it: its configuration
//! directory, but what it rebuilds and the credentials an adapter reads its upstream's
//! with, which are written again from the secret store; and its mount tree.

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

/// Copy what `placed` keeps beneath `stack` into an archive at `into`, taken at `stamp`.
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
) -> Result<(), Box<Problem>> {
    let service = placed.service.as_str();
    let declared: Vec<(String, String)> = placed
        .fields
        .rebuilt
        .iter()
        .map(|path| (service.to_owned(), path.clone()))
        .collect();
    let mut left_out = crate::backup::rebuilt(Some(service), &declared);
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
        sensitive: true,
    };
    crate::backup::run::set_aside(ctx, &plan, into, stamp).await
}

/// Put what `service` kept, copied into the archive at `from`, back beneath `stack` in place
/// of what is there.
///
/// # Errors
///
/// Why it could not be.
pub(super) async fn back(
    ctx: &Ctx,
    stack: &Path,
    service: &str,
    from: &Path,
) -> Result<(), String> {
    let archives = ctx
        .archives
        .as_ref()
        .ok_or("this run has nowhere it keeps archives")?;
    let trees = [CONFIGURATION_TREE, MOUNT_TREE];
    let targets = trees.map(|tree| (within(tree, service), stack.join(tree)));
    let parts = trees.map(|tree| (within(tree, service), format!("{service} configuration")));
    let meter = Starting::of(ctx).begin(What::Restore, scoped(service), 0, parts.to_vec());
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
