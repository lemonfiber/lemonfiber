//! The listener the stack's own containers reach the core at: where a service tells the core
//! what happened and where a renderer reads the metrics, apart from the web interface.
//!
//! It is served only where a service here tells events or draws metrics, by one run at a time:
//! the background job that scrapes the metrics, a console while that job does not run, or an
//! act for as long as it runs while neither does. Its port is drawn once and kept, and the
//! run that serves it goes by what is kept: every run that draws, waits or serves reads and
//! writes the one record.

use std::collections::BTreeSet;
use std::net::Ipv4Addr;
use std::time::Duration;

use crate::app::Ctx;
use crate::plugin::Installed;
use crate::wiring::Fillers;

mod acting;
mod asked;
mod drawing;
mod holding;
mod record;
mod serving;

pub use acting::Act;
pub(crate) use acting::{during, outlasting, served, Served};
pub(crate) use asked::{answers, pinned, reached, reached_inside, reaching, Inside};
pub(crate) use drawing::Drawing;
pub use holding::Keeping;
pub use record::Holder;
pub(crate) use record::LOCKS;
pub use serving::{Listened, Listens, Nowhere, Untaken};

/// The command that has the listener served for as long as this machine runs.
pub(crate) const HOSTED: &str = "lemonfiber hosting install metrics";

/// How often the run that serves it, or waits to, reads what is kept.
pub(crate) const LOOK: Duration = Duration::from_secs(2);

/// One of the two doors the listener answers at.
#[derive(Debug, Clone, Copy)]
pub enum Door {
    /// Where a service tells the core what happened.
    Telling,
    /// Where a renderer reads the metrics.
    Reading,
}

impl Door {
    /// Whether `presented` is a key minted for it, in a time that says nothing of how much of
    /// it is right.
    #[must_use]
    pub fn opens(self, ctx: &Ctx, presented: &str) -> bool {
        match self {
            Self::Telling => crate::notify::events::holds(ctx, presented),
            Self::Reading => crate::metrics_query::holds(ctx, presented),
        }
    }
}

/// What a fence is handed: the address a container reaches this machine at, and the
/// listener's port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Opening {
    /// The one IPv4 address the engine gives this machine in a container's hosts file.
    pub(crate) address: Ipv4Addr,
    /// The listener's port.
    pub(crate) port: u16,
}

impl std::fmt::Display for Opening {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}:{}", self.address, self.port)
    }
}

/// The opening a fence is handed, where a run has served the listener on the port now kept.
/// It stays while the listener is stopped.
///
/// # Errors
///
/// Why there is none: no port is drawn, no run has served it there, or the engine gives this
/// machine no one address a fence opens to.
pub(crate) fn opening(ctx: &Ctx) -> Result<Opening, String> {
    record::read(ctx)?.opening(ctx)
}

/// Whether a service among `fillers` tells the core what happened or draws its metrics.
pub(crate) fn needed(fillers: &Fillers) -> bool {
    let tells = fillers.services().any(|one| {
        crate::notify::events::TOLD_OVER
            .iter()
            .any(|(capability, major)| one.contracted(capability, *major))
    });
    tells
        || fillers
            .filling(lemonfiber_contract::capabilities::metrics::render::CAPABILITY)
            .is_some()
}

/// Settle where the listener is served for `fillers`, as an act would leave them: the
/// engine asked where a container reaches this machine, and a port drawn as `drawing` says.
/// Whether the port or the address changed. Where nothing here needs the listener, that it is
/// wanted no more; on a rehearsal, nothing.
///
/// # Errors
///
/// Why no port could be drawn or kept.
pub(crate) async fn settled(
    ctx: &Ctx,
    fillers: &Fillers,
    drawing: Drawing,
) -> Result<bool, String> {
    if ctx.dry_run {
        return Ok(false);
    }
    if needed(fillers) {
        return drawing::prepared(ctx, drawing).await;
    }
    record::unwanted(ctx)?;
    Ok(false)
}

/// Settle and serve the listener before a project written from `manifest` and `installed`
/// is, a port drawn as `drawing` says: held for as long as what this answers is, or nothing
/// where nothing in them needs it.
///
/// # Errors
///
/// Why it is served by no run.
pub(crate) async fn readied(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[Installed],
    drawing: Drawing,
) -> Result<Option<Served>, String> {
    let project =
        crate::app::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let alone: BTreeSet<String> = crate::seed::run::unmanaged(ctx, manifest, installed);
    let fillers =
        crate::seed::run::filled(ctx, manifest, installed, project.as_deref()).leaving(alone);
    settled(ctx, &fillers, drawing).await?;
    if !needed(&fillers) {
        return Ok(None);
    }
    served(ctx).await.map(Some)
}

#[cfg(test)]
pub(crate) mod tests;
