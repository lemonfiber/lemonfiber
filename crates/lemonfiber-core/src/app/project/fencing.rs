//! What the engine is asked before a start or an apply writes a project holding a fence
//! or an egress.
//!
//! For a fence, first whether its containers can hold the rules a fence installs: the
//! fence image's `fence nftables`, run once in a container of its own on no network,
//! holding no capability but `NET_ADMIN`, with a read-only root filesystem and no mount,
//! and removed once it ends. Then, where they can or an egress is written, the addresses
//! of the engine's host: `fence addresses`, run once on the host's network with every
//! capability dropped, a read-only root filesystem and no mount, and removed once it ends.
//! Both are asked again every time, so an engine that changed since the last start, or an
//! address the host took since, is what the next fence and egress are written for.

use std::path::Path;

use lemonfiber_manifest::Service;

use super::super::Ctx;
use crate::config::{store, REACH_REGISTRY_KEY};
use crate::fence::asking::{ran, unanswered, Engine};
use crate::fence::{HELD, HOLDS, MEMORY_MIB, NFTABLES_HELD};
use crate::plugin::program::MEBIBYTE;
use crate::plugin::Installed;
use crate::ports::program::{Ended, Joined};

#[cfg(test)]
pub(crate) use crate::fence::asking::{ASKED, PROBED};

/// The argument the fence image asks a service from inside its network namespace under.
pub(crate) const ASKING: &str = "ask";

/// The engine `ctx` runs the fence image on, pulling it first where it may reach a
/// registry.
pub(super) fn engine(ctx: &Ctx) -> Engine<'_> {
    Engine {
        program: ctx.seams.program.as_ref(),
        pull: ctx.settings.reaching.allows(REACH_REGISTRY_KEY),
    }
}

/// Ask the engine whether its containers hold the rules a fence installs, where a service
/// of `stack`'s or of `installed`'s is fenced, and for its host's addresses, where they do
/// or a service declares egress, `image` being the fence this build pins; keep each answer
/// where the project reads it, and say why one is not kept, where it is not. A rehearsal
/// runs and keeps nothing.
pub(crate) async fn readied(
    ctx: &Ctx,
    stack: &[Service],
    installed: &[Installed],
    image: Option<&str>,
) -> Option<String> {
    let fenced = fenced(stack, installed);
    let egressed = egressed(stack, installed);
    if ctx.dry_run || !(fenced || egressed) {
        return None;
    }
    let image = image?;
    let directory = super::directory(ctx)?;
    let (probed, unkept) = if fenced {
        let probed = crate::fence::asking::probed(engine(ctx), image, &[]).await;
        let held = if probed.is_ok() { HOLDS } else { "" };
        let unkept = kept(&directory.join(NFTABLES_HELD), held).err();
        (probed, unkept)
    } else {
        (Ok(()), None)
    };
    let answered = match (&probed, egressed) {
        (Err(_), false) => None,
        _ => Some(crate::fence::asking::asked(engine(ctx), image).await),
    };
    let text = answered
        .as_ref()
        .and_then(|answer| answer.as_ref().ok())
        .map(|held| {
            held.iter()
                .flat_map(|address| [address.to_string(), "\n".to_owned()])
                .collect::<String>()
        })
        .unwrap_or_default();
    let why = kept(&directory.join(HELD), &text).err();
    probed
        .err()
        .or_else(|| answered.and_then(Result::err))
        .or(unkept)
        .or(why)
}

/// Whether a service of `stack`'s or of `installed`'s declares egress, whose egress
/// refuses the addresses of the engine's host.
fn egressed(stack: &[Service], installed: &[Installed]) -> bool {
    stack.iter().any(|service| service.egress.is_some())
        || installed
            .iter()
            .any(|one| one.services.iter().any(crate::plugin::Placed::egressed))
}

/// Whether a service of `stack`'s or of `installed`'s declares itself fenced or held
/// inside the stack, either of which runs behind a fence.
fn fenced(stack: &[Service], installed: &[Installed]) -> bool {
    stack
        .iter()
        .any(|service| service.fenced() || service.internal())
        || installed.iter().any(|one| {
            one.services.iter().any(|placed| {
                placed
                    .fields
                    .network
                    .as_ref()
                    .is_some_and(|network| network.fenced || network.internal)
            })
        })
}

/// What the service whose network namespace the running container `namespace` holds
/// answered `method` on `path` at `port`, as the fence `image` prints it, run once as
/// `fence ask` joined to that namespace with every capability dropped, a read-only root
/// filesystem and the fence's own memory limit, and removed once it ends; or why it
/// printed nothing that can be read.
pub(crate) async fn asked_inside(
    ctx: &Ctx,
    image: &str,
    namespace: &str,
    (method, port, path): (&str, u16, &str),
) -> Result<Vec<u8>, String> {
    let port = port.to_string();
    let what = format!("to ask {path} inside the network of {namespace}");
    let ran = ran(
        engine(ctx),
        image,
        &[ASKING, method, &port, path],
        (Joined::Namespace(namespace.to_owned()), None),
        (&[], i64::from(MEMORY_MIB) * MEBIBYTE),
        &what,
    )
    .await?;
    match ran.ended {
        Ended::Exited(0) => Ok(ran.stdout),
        ended => Err(unanswered(ended, &what)),
    }
}

/// Write `text` to `path` owner-only, or say why it was not written.
pub(super) fn kept(path: &Path, text: &str) -> Result<(), String> {
    store::write(path, text).map_err(|failure| failure.to_string())
}

#[cfg(test)]
mod tests;
