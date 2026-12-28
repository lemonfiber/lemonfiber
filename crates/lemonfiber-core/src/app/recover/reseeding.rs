//! Writing a plugin's minted secret back into a starting file a replacement wrote.
//!
//! The journal never keeps what the file held, since the file holds the secret. So the value
//! goes back the way it came in: the secret store holds it again once its own change is put
//! back, and the shipped file says which line it stands on. That line is all an undo looks
//! at, since the service writes the rest of the file as it runs: it goes back while the line
//! holds the value the replacement wrote, and is refused where it holds anything else.

use std::path::{Component, Path, PathBuf};

use crate::error::Problem;
use crate::journal::{Change, Kind};
use crate::ports::filesystem::{Beneath, Readable};
use crate::rollback::Standing;

use super::refusing::Fault;
use super::Ctx;

/// What is said of a starting file reached through a link.
const LINKED: &str = "it is reached through a link";

/// What is said of a starting file the plugin's kept files no longer include.
const UNKEPT: &str = "the files kept for the plugin no longer say which line its secret stands on";

/// What is said of a secret that no longer holds what the change being undone wrote.
const CHANGED: &str =
    "its secret was changed again since, so this change's value is not the one held";

/// Why `change`, one of `changes`, cannot be put back, where it wrote a new value of a
/// secret into a starting file and the line it stands on no longer holds that value.
pub(crate) fn unseedable(ctx: &Ctx, changes: &[Change], change: &Change) -> Option<Standing> {
    let Kind::Seeded {
        path,
        plugin,
        secret,
        ..
    } = &change.kind
    else {
        return None;
    };
    let name = crate::settings::named(plugin, secret);
    let wrote = changes.iter().rev().find_map(|one| match &one.kind {
        Kind::Secret {
            name: of, current, ..
        } if one.at == change.at && *of == name => current.as_deref(),
        _ => None,
    });
    let judged = found(ctx, Path::new(path), plugin)?.and_then(|file| {
        let secrets = crate::settings::Stores::of(ctx).secrets;
        let value = secrets
            .value(&name)
            .filter(|_| wrote.is_some() && secrets.fingerprint(&name).as_deref() == wrote)
            .ok_or_else(|| CHANGED.to_owned())?;
        crate::plugin::seeding::holding(&file.template, &file.current, secret, value)
    });
    judged.err().map(|why| {
        Standing::refused(
            &format!("{path} cannot be given the old value of {secret}: {why}"),
            Some("put the later change back first, or replace the secret again"),
        )
    })
}

/// Every service, running or not, that reads a starting file one of `run` wrote a new value
/// into, but the plugin `leaving`'s.
pub(crate) fn written_for(ctx: &Ctx, run: &[&Change], leaving: Option<&str>) -> Vec<String> {
    crate::app::project::directory(ctx)
        .map(|stack| {
            run.iter()
                .filter_map(|change| match &change.kind {
                    Kind::Seeded { path, plugin, .. } if leaving != Some(plugin.as_str()) => {
                        beneath(&stack, Path::new(path)).map(|(service, _)| service)
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Every running service that reads a starting file one of `run` wrote a new value into,
/// but the plugin `leaving`'s, and every service inside the network of one: what stops while
/// those files are written.
///
/// # Errors
///
/// Why what runs could not be read, where one of `run` replaced a secret lemonfiber minted
/// or a credential of a service, which a service may be running on.
pub(crate) async fn read_by(
    ctx: &Ctx,
    run: &[&Change],
    leaving: Option<&str>,
) -> Result<Vec<String>, String> {
    let owners = written_for(ctx, run, leaving);
    let replaced = run.iter().any(|change| {
        matches!(
            &change.kind,
            Kind::Secret { name, from, previous: Some(_), .. }
                if from == crate::settings::Source::Minted.as_str()
                    || crate::settings::legacy::of_a_service(name)
        )
    });
    if owners.is_empty() && (leaving.is_some() || !replaced) {
        return Ok(owners);
    }
    crate::app::project::running_with_insiders(ctx, &owners).await
}

/// The starting file at `path` written with the value the secret store holds of `plugin`'s
/// `secret` where the shipped file puts its placeholder; nothing where it is gone, or the
/// store holds none.
///
/// # Errors
///
/// Where the file is reached through a link, or the value cannot be written into it.
pub(super) fn reseeded(
    ctx: &Ctx,
    path: &str,
    plugin: &str,
    secret: &str,
) -> Result<(), Box<Problem>> {
    let at = Path::new(path);
    let refused = |reason: String| {
        Box::new(
            Fault::NotRewound {
                path: at.to_path_buf(),
                reason,
            }
            .problem(),
        )
    };
    let secrets = crate::settings::Stores::of(ctx).secrets;
    let held = found(ctx, at, plugin).zip(secrets.value(&crate::settings::named(plugin, secret)));
    let Some((file, value)) = held else {
        return Ok(());
    };
    let file = file.map_err(&refused)?;
    let random = ctx.seams.random.as_ref();
    let current = file.current.as_bytes();
    let bytes = crate::plugin::seeding::replaced(&file.template, current, secret, value, random)
        .map_err(&refused)?;
    bytes.map_or(Ok(()), |bytes| {
        ctx.seams
            .confined
            .written(at, &file.stack, &bytes, Readable::Owner)
            .map_err(|fault| refused(fault.message))
    })
}

/// A starting file as it stands, and as its plugin shipped it.
struct Found {
    /// The stack it lies beneath.
    stack: PathBuf,
    /// What it holds.
    current: String,
    /// What was shipped for it.
    template: Vec<u8>,
}

/// The starting file of `plugin` at `at`: nothing where there is no stack or it is gone, and
/// why where it cannot be read or nothing kept says what was shipped for it.
fn found(ctx: &Ctx, at: &Path, plugin: &str) -> Option<Result<Found, String>> {
    let stack = crate::app::project::directory(ctx)?;
    let kept = crate::app::plugins::kept::root(ctx, plugin)?;
    let (service, file) = beneath(&stack, at)?;
    let current = match ctx.seams.confined.read(at, &stack) {
        Beneath::Read(text) => text,
        Beneath::Absent => return None,
        Beneath::Escaped => return Some(Err(LINKED.to_owned())),
    };
    let starting = crate::plugin::program::Starting {
        root: &kept,
        service: &service,
    };
    let template = crate::plugin::program::shipped(Some(starting)).and_then(|shipped| {
        shipped
            .into_iter()
            .find_map(|(named, bytes)| (Path::new(&named) == file).then_some(bytes))
            .ok_or_else(|| UNKEPT.to_owned())
    });
    Some(template.map(|template| Found {
        stack,
        current,
        template,
    }))
}

/// The service whose configuration directory beneath `stack` holds `at`, and where it is
/// beneath that directory.
fn beneath<'a>(stack: &Path, at: &'a Path) -> Option<(String, &'a Path)> {
    let within = at
        .strip_prefix(crate::project::entry::services_config_dir(stack))
        .ok()?;
    let mut components = within.components();
    let service = Some(components.next()?).filter(|first| matches!(first, Component::Normal(_)))?;
    Some((
        service.as_os_str().to_str()?.to_owned(),
        components.as_path(),
    ))
}
