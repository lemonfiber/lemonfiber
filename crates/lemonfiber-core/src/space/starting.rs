//! Whether a service has the room it needs to start again, asked before anything stops it.
//!
//! What a service needs is its own to say: its plugin declares it as `needs_free_mib`, and a
//! service that declares none is asked nothing here.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::app::Ctx;
use crate::bytes::humanize;
use crate::error::codes::space::NO_ROOM_TO_START;
use crate::error::Problem;
use crate::plugin::{configuration, mount_tree, Installed, Placed};

/// The bytes in one MiB.
const MIB: u64 = 1024 * 1024;

/// What an act writes before it starts a service again, at the moment it holds the most.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Writes {
    /// Where it writes it.
    pub(crate) at: PathBuf,
    /// How many bytes.
    pub(crate) bytes: u64,
}

/// One disk a service keeps its files on, with too little free for it to start.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Short {
    /// The service.
    service: String,
    /// Where on the disk it keeps its files.
    at: PathBuf,
    /// The bytes it needs free there, with what the act itself writes.
    needs: u64,
    /// The bytes free there.
    free: u64,
}

impl Short {
    /// What is short, as an operator reads it.
    fn said(&self) -> String {
        format!(
            "{} needs {} free at {} and has {}, which is {} too little",
            self.service,
            humanize(self.needs),
            self.at.display(),
            humanize(self.free),
            humanize(self.needs.saturating_sub(self.free))
        )
    }
}

/// Nothing where each of `services` that says how much room it needs has it on every disk it
/// keeps its files on, once the act has written `writes`. A disk that cannot be read refuses
/// nothing, and is said.
///
/// # Errors
///
/// The refusal, naming each service that is short, the disk, and how much.
pub(crate) async fn to_start_again(
    ctx: &Ctx,
    services: &[String],
    writes: &[Writes],
) -> Result<(), Box<Problem>> {
    room(ctx, needing(ctx, services), writes).await
}

/// [`to_start_again`], for the services of `would`, the version of a plugin that is to come on.
///
/// # Errors
///
/// The same refusal.
pub(crate) async fn to_come_on(
    ctx: &Ctx,
    would: &Installed,
    writes: &[Writes],
) -> Result<(), Box<Problem>> {
    room(
        ctx,
        would.services.iter().filter_map(needs).collect(),
        writes,
    )
    .await
}

/// Nothing where each of `needing` has the bytes it needs once the act has written `writes`.
///
/// # Errors
///
/// The refusal, naming each that does not.
async fn room(
    ctx: &Ctx,
    needing: Vec<(String, u64)>,
    writes: &[Writes],
) -> Result<(), Box<Problem>> {
    let short = measured(ctx, needing, writes).await;
    if short.is_empty() {
        return Ok(());
    }
    let said: Vec<String> = short.iter().map(Short::said).collect();
    Err(Box::new(Problem::declared(
        NO_ROOM_TO_START,
        format!(
            "Nothing was stopped, because it would not start again: {}",
            said.join("; ")
        ),
    )))
}

/// What to say as each of `services` is stopped that has too little room to start again.
pub(crate) async fn once_stopped(ctx: &Ctx, services: &[String]) -> Option<String> {
    let short = measured(ctx, needing(ctx, services), &[]).await;
    (!short.is_empty()).then(|| {
        let said: Vec<String> = short.iter().map(Short::said).collect();
        format!(
            "It does not start again until there is room: {}.",
            said.join("; ")
        )
    })
}

/// Each disk one of `needing` keeps its files on with less free than the bytes it needs, where
/// the act writes `writes` first, saying each that cannot be read.
async fn measured(ctx: &Ctx, needing: Vec<(String, u64)>, writes: &[Writes]) -> Vec<Short> {
    let Some(stack) =
        crate::app::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref())
    else {
        return Vec::new();
    };
    let mut taken: BTreeMap<PathBuf, u64> = BTreeMap::new();
    if !needing.is_empty() {
        for one in writes {
            let on = taken.entry(point_of(ctx, &one.at).await).or_default();
            *on = on.saturating_add(one.bytes);
        }
    }
    let mut short = Vec::new();
    for (service, needs) in needing {
        let mut disks = BTreeMap::new();
        for at in [
            configuration(&stack, &service),
            mount_tree(&stack, &service),
        ] {
            let facts = ctx.seams.filesystem.describe(&at).await;
            disks.entry(facts.point.clone()).or_insert((at, facts));
        }
        for (at, facts) in disks.into_values() {
            if facts.total == 0 {
                let unread = format!(
                    "How much is free at {} could not be read; {service} needs {} there to \
                     start again.",
                    at.display(),
                    humanize(needs)
                );
                ctx.narrator.say(&unread).await;
                continue;
            }
            let first = taken.get(&facts.point).copied().unwrap_or_default();
            let needs = needs.saturating_add(first);
            if facts.available < needs {
                short.push(Short {
                    service: service.clone(),
                    at,
                    needs,
                    free: facts.available,
                });
            }
        }
    }
    short
}

/// Where the disk holding `at` is mounted.
async fn point_of(ctx: &Ctx, at: &Path) -> PathBuf {
    ctx.seams.filesystem.describe(at).await.point
}

/// Each of `services` that says how much room it needs to start, with the bytes.
fn needing(ctx: &Ctx, services: &[String]) -> Vec<(String, u64)> {
    let register = crate::app::plugins::read(ctx);
    register
        .iter()
        .flat_map(crate::plugin::Register::installed)
        .flat_map(|plugin| &plugin.services)
        .filter(|placed| services.contains(&placed.service))
        .filter_map(needs)
        .collect()
}

/// `placed` with the bytes it needs free to start, where it says how much.
fn needs(placed: &Placed) -> Option<(String, u64)> {
    placed
        .needs_free_mib
        .map(|mib| (placed.service.clone(), u64::from(mib) * MIB))
}

#[cfg(test)]
mod tests;
