//! Reaching a plugin's adapter service over the contracts it speaks.
//!
//! The core runs on the host, so it reaches an adapter on the host's loopback interface,
//! at the host port the engine gave the port the adapter listens on, under the key the
//! install wrote beside the adapter's configuration. An adapter running inside the egress
//! guard it fronts has that port published by the guard, and one running behind a fence by
//! the fence. Each of the three is read where
//! it is held, and nothing here composes an address from anything else.

use std::path::Path;
use std::sync::Arc;

use lemonfiber_contract::adapter::KEY_FILE;
use lemonfiber_contract::Contracted;

use super::container::LOOPBACK;
use super::{key_file, Placed};
use crate::app::Ctx;
use crate::ports::filesystem::Beneath;
use crate::wiring::Filler;

/// The adapter `placed` is, asked over its contracts, or why it cannot be reached.
///
/// # Errors
///
/// A sentence saying what is missing: the port it speaks on, its key, or the engine's
/// word on where that port is published.
pub(crate) async fn reached(
    ctx: &Ctx,
    stack: &Path,
    placed: &Placed,
) -> Result<Contracted, String> {
    asked(
        ctx,
        (&placed.service, placed.inside()),
        (placed.contract_port(), &placed.speaks),
        &key_file(stack, &placed.service),
    )
    .await
}

/// The service filling a capability, asked over the contracts it speaks and named by the plugin
/// that brought it, or why it cannot be reached.
///
/// # Errors
///
/// As [`reached`], and where the stack has not been written to this machine, so there
/// is no key beside the service to read.
pub(crate) async fn filling(ctx: &Ctx, filler: &Filler) -> Result<Contracted, String> {
    let found = filling_unseen(ctx, filler).await;
    if filler.id.contains("jellyfin") || filler.id.contains("decline") {
        let said = match &found {
            Ok(_) => "a way to it".to_owned(),
            Err(why) => format!("NO WAY: {why}"),
        };
        let (id, port, inside) = (&filler.id, filler.contract, filler.inside.as_deref());
        looked(&format!(
            "filling {id} contract={port:?} inside={inside:?} {:?}: {said}",
            ctx.keeping
        ));
    }
    found
}

/// What this program is called, as the probe tells one build from another.
fn program() -> String {
    let at = std::env::current_exe().ok();
    let name = at.as_deref().and_then(std::path::Path::file_name);
    name.map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Add `line` to what the probe reads, where it asked for it.
pub(crate) fn looked(line: &str) {
    use std::io::Write as _;
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let at = at.map(|at| at.as_millis()).unwrap_or_default();
    let into = std::fs::OpenOptions::new()
        .append(true)
        .open("/tmp/lemonfiber-looks.txt");
    if let Ok(mut into) = into {
        let _ = into
            .write_all(format!("{at} {} {} {line}\n", std::process::id(), program()).as_bytes());
    }
}

/// [`filling`], with nothing told to the probe.
async fn filling_unseen(ctx: &Ctx, filler: &Filler) -> Result<Contracted, String> {
    let service = &filler.id;
    let key = filler
        .confined_to
        .as_ref()
        .map(|configuration| configuration.join(KEY_FILE))
        .ok_or_else(|| format!("{service} has no configuration on this machine to hold its key"))?;
    asked(
        ctx,
        (service, filler.inside.as_deref()),
        (filler.contract, &filler.contracts),
        &key,
    )
    .await
    .map(|adapter| adapter.brought_by(filler.brought_by()))
}

/// `service`, running inside `inside` where it names one, speaking the contracts `speaks`
/// on `contract` with its key at `key`, asked over them.
async fn asked(
    ctx: &Ctx,
    (service, inside): (&str, Option<&str>),
    (contract, speaks): (Option<u16>, &[String]),
    key: &Path,
) -> Result<Contracted, String> {
    let contract =
        contract.ok_or_else(|| format!("{service} says no port it speaks its contracts on"))?;
    let key = keyed(ctx, key, service)?;
    let port = published(ctx, inside.unwrap_or(service), contract).await?;
    Ok(Contracted::new(
        Arc::clone(&ctx.seams.http),
        format!("http://{LOOPBACK}:{port}"),
        service,
        key,
    )
    .declaring(speaks))
}

/// The key written beside `service`'s configuration, read as a file its container may
/// have touched.
fn keyed(ctx: &Ctx, at: &Path, service: &str) -> Result<String, String> {
    let within = at.parent().unwrap_or(at);
    match ctx.seams.confined.read(at, within) {
        Beneath::Read(written) if !written.trim().is_empty() => Ok(written.trim().to_owned()),
        Beneath::Read(_) | Beneath::Absent => {
            Err(format!("{service} holds no key to be asked with"))
        }
        Beneath::Escaped => Err(format!(
            "{service}'s key is not a plain file of its own, so it was not read"
        )),
    }
}

/// The host port the engine published `listens` on for `service`, on loopback: on its own
/// container, or on that of its fence where its own publishes none.
///
/// # Errors
///
/// A sentence saying the engine would not answer, or that neither publishes such a port.
pub(crate) async fn published(ctx: &Ctx, service: &str, listens: u16) -> Result<u16, String> {
    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_err(|_| format!("the engine would not say where {service} is published"))?;
    let on = |holder: &str| {
        containers
            .iter()
            .filter(|container| container.service == holder)
            .flat_map(|container| &container.published)
            .find(|published| published.private == listens && published.address.is_loopback())
            .map(|published| published.port)
    };
    on(service)
        .or_else(|| on(&crate::app::project::fence_beside(ctx, service)?))
        .ok_or_else(|| {
            format!("{service} publishes no port on this machine's loopback for {listens}")
        })
}

#[cfg(test)]
mod tests;
