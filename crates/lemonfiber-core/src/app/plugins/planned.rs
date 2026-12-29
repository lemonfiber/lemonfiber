//! What installing a plugin writes: its own directories, keys, secrets and starting files,
//! the networks of the project with it beside everything else installed here, and that
//! project.

use std::path::Path;

use futures_util::future::OptionFuture;
use lemonfiber_manifest::Manifest;

use super::super::project::Asked;
use super::super::Ctx;
use crate::error::{Problem, Remedy};
use crate::fence::asking::{MAPPED, UNMAPPED};
use crate::fence::Unfenced;
use crate::listener::Drawing;
use crate::plugin::{Installed, Register, Write};
use crate::settings::Resolved;
use crate::stack::compose::Action;

/// What installing `installed` writes beside everything else installed here, in place of
/// any version of it already among them.
///
/// # Errors
///
/// Where `DATA_ROOT` is refused, the stack's manifest or the record of what is installed
/// cannot be read, or the project was edited since lemonfiber last wrote it.
pub(crate) fn writes(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    source: Option<&Path>,
) -> Result<Vec<Write>, Box<Problem>> {
    let starting = match source {
        Some(source) => crate::plugin::seeding::shipped_by(installed, source)
            .map_err(|why| Box::new(unshipped(&installed.plugin, &why)))?,
        None => Vec::new(),
    };
    let starting = crate::plugin::seeding::starting(starting, stack, &|at| at.exists());
    super::super::project::rooted(ctx)?;
    super::super::project::unedited(ctx)?;
    let manifest = super::writing::stack_manifest(ctx)?;
    let beside = beside(&super::read(ctx)?, installed);
    let resolved = Resolved::of(ctx, Some(&manifest), &beside);
    let project = generated(ctx, &manifest, &beside, &resolved);
    let at = stack.join(crate::project::FILE);
    let previous = super::super::project::held(ctx);
    let project = (previous.as_deref() != Some(project.text.as_str()))
        .then(|| Write::project(at, previous, project.text));
    Ok(resolved
        .reading(|reading| crate::plugin::writes(installed, stack, reading, starting, project)))
}

/// The project as installing each of `parts` leaves it, and each of its networks that is taken
/// away and created again for it; nothing where the stack or the record of what is installed
/// cannot be read.
pub(crate) async fn ending(ctx: &Ctx, parts: &[Installed]) -> Option<(String, Vec<String>)> {
    let manifest = super::writing::stack_manifest(ctx).ok()?;
    let register = holding(super::read(ctx).ok()?, parts);
    let every = register.installed();
    let resolved = Resolved::of(ctx, Some(&manifest), every);
    let text = generated(ctx, &manifest, every, &resolved).text;
    let topology = super::super::project::placed_on(ctx, &manifest, every);
    let rehearsing = ctx.clone().rehearsing();
    let recreated = super::super::project::networks_ensured(&rehearsing, &topology)
        .await
        .map(|networking| networking.recreated)
        .unwrap_or_default();
    Some((text, recreated))
}

/// Ask the engine's host what starting `installed`'s services reads of it, and keep each
/// answer where the project reads it: what a fence or an egress needs where the project
/// written with it holds one, and nothing for either where the stack or the register
/// cannot be read, which holds every such service back.
pub(crate) async fn asked(ctx: &Ctx, installed: &Installed) -> Asked {
    let with_it = super::writing::stack_manifest(ctx)
        .ok()
        .zip(super::read(ctx).ok())
        .map(|(manifest, register)| {
            let beside = beside(&register, installed);
            (manifest, beside)
        });
    let guarded = with_it
        .as_ref()
        .map(|(manifest, beside)| super::super::project::guarded(ctx, manifest, beside))
        .unwrap_or_default();
    let asked =
        super::super::project::host_asked(ctx, &[], std::slice::from_ref(installed), &guarded)
            .await;
    let listening = OptionFuture::from(with_it.as_ref().map(|(manifest, beside)| {
        super::super::project::listener_readied(ctx, manifest, beside, Drawing::First)
    }))
    .await
    .flatten();
    Asked { listening, ..asked }
}

/// Refuse to start `installed`'s services where the project written with it holds a
/// fenced one of them back, naming it and why, and why the engine's host was not asked
/// its addresses, where `asked` says, with the rate limit the fence's image was refused for
/// beneath it, where that is why.
///
/// # Errors
///
/// Where a fenced service of `installed`'s is held back, or the stack's manifest or the
/// record of what is installed cannot be read.
pub(crate) fn fenced(ctx: &Ctx, installed: &Installed, asked: &Asked) -> Result<(), Box<Problem>> {
    let manifest = super::writing::stack_manifest(ctx)?;
    let beside = beside(&super::read(ctx)?, installed);
    let resolved = Resolved::of(ctx, Some(&manifest), &beside);
    let project = generated(ctx, &manifest, &beside, &resolved);
    let services: Vec<String> = installed
        .services
        .iter()
        .map(|placed| placed.service.clone())
        .collect();
    let held = project
        .unfenced
        .iter()
        .find(|(service, _)| services.contains(service))
        .map(|(_, why)| why);
    let unanswered = held.is_some_and(Unfenced::unanswered);
    let covered = matches!(held, Some(Unfenced::Covered(_)));
    crate::app::engine::held_back(&Action::Start(services), &project)
        .map(|_| ())
        .map_err(|refused| {
            let why = [refused.detail.clone(), asked.fencing.clone()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("; ");
            let mapped = why.contains(MAPPED);
            let mut refused = refused.with_detail(why);
            if mapped {
                refused.remedies = vec![Remedy::new(UNMAPPED)];
            }
            if covered {
                refused.remedies = vec![Remedy::new(format!(
                    "Ask whoever made {} for an image without that link",
                    installed.plugin
                ))];
            }
            Box::new(if unanswered {
                ctx.given_up.beneath(refused)
            } else {
                refused
            })
        })
}

/// The project `manifest`'s services and `beside`'s come to, as `resolved` reads them.
fn generated(
    ctx: &Ctx,
    manifest: &Manifest,
    beside: &[Installed],
    resolved: &Resolved,
) -> crate::project::Project {
    super::super::project::generated(
        manifest,
        beside,
        &crate::app::targets::chosen_fillers(ctx),
        resolved,
    )
}

/// Every network of the project with `installed` beside everything else installed here,
/// made through the engine where it does not hold it as the project gives it: before the
/// document naming them is written, so a fence on a network `installed` brings reads that
/// network's subnet, and before its services start on them; what was created, created
/// again and displaced.
///
/// # Errors
///
/// Where the register cannot be read, or a network cannot be made.
pub(crate) async fn networked(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &Installed,
) -> Result<super::super::project::Networking, Box<Problem>> {
    let register = super::read(ctx)?;
    let topology = super::super::project::placed_on(ctx, manifest, &beside(&register, installed));
    super::super::project::networks_ensured(ctx, &topology).await
}

/// What `register` holds with `installed` in place of any version of it, in the order it is
/// held once that is recorded: the project names the services in this order, so a container
/// created before the record is kept is the one the record then asks for.
pub(crate) fn beside(register: &Register, installed: &Installed) -> Vec<Installed> {
    holding(register.clone(), std::slice::from_ref(installed))
        .installed()
        .to_vec()
}

/// `register` with each of `parts` in place of any version of it.
fn holding(mut register: Register, parts: &[Installed]) -> Register {
    for part in parts {
        register.replace(part.clone());
    }
    register
}

/// Why a plugin whose starting files were read when it was accepted could not have them
/// read again to be written.
fn unshipped(plugin: &str, why: &str) -> Problem {
    Problem::new(
        crate::error::codes::plugin::UNREADABLE,
        format!("{plugin}'s starting files could not be read"),
        "Nothing was installed and nothing was written.",
        crate::error::Remedy::new("Check the plugin's config directory, then install it again"),
    )
    .with_detail(why.to_owned())
}
