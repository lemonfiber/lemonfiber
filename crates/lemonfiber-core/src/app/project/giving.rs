//! Each directory root owns that the project mounts into a service, given to the user that
//! service runs as before it starts, where lemonfiber runs as root, which no service runs as.
//!
//! What lemonfiber made in such a directory goes with it, as the journal or [`WRITTEN`]
//! names it, and nothing else in it does, so nothing a service wrote changes hands. Nothing is
//! given on the word of a record somebody but root can change, unless this run made it. What
//! lemonfiber writes there afterwards is that user's from the start ([`Confined`]).
//!
//! [`Confined`]: crate::ports::filesystem::Confined

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use lemonfiber_contract::adapter::{EVENTS_KEY_FILE, KEY_FILE, REQUEST_KEY_FILE, UPSTREAM_FILE};
use lemonfiber_manifest::container::{IdVariables, UserMode};

use super::super::Ctx;
use crate::certificate::{fronted, internal};
use crate::error::{Diagnose, Problem};
use crate::journal::Kind;
use crate::pass::File;
use crate::plugin::adapting::{running_as, HANDED_TO};
use crate::plugin::{user_of, Installed};
use crate::project::belonging::belonging;
use crate::stack::Failure;

/// Every file lemonfiber writes into a service's configuration directory that the journal
/// does not name, beneath that directory; the certificates it makes are
/// [`crate::certificate::declared::files`].
const WRITTEN: [&str; 13] = [
    KEY_FILE,
    REQUEST_KEY_FILE,
    EVENTS_KEY_FILE,
    UPSTREAM_FILE,
    File::Key.name(),
    File::Paths.name(),
    File::Renewals.name(),
    internal::INTERNAL,
    internal::NEXT,
    internal::PREVIOUS,
    fronted::CERTIFICATE,
    fronted::KEY,
    fronted::AUTHORITY,
];

/// Give each of `sources` beneath `directory`, and what lemonfiber made in it, to the user
/// and group the project `text` says it belongs to, where it is root's; and the data
/// location to the user and group the services run as, where lemonfiber made it. `bringing`
/// is the plugin an install or update puts in, which is not on the record yet.
///
/// A data location that cannot be given is left to the doctor to say.
///
/// # Errors
///
/// Where a directory or what is in it is reached through a link or cannot be given.
pub(crate) fn given(
    ctx: &Ctx,
    (directory, text): (&Path, &str),
    sources: &[PathBuf],
    bringing: Option<&Installed>,
) -> Result<(), Box<Problem>> {
    if ctx.dry_run {
        return Ok(());
    }
    let confined = ctx.seams.confined.as_ref();
    let project = directory.join(crate::project::FILE);
    let otherwise = running_as(directory).unwrap_or(HANDED_TO);
    let roots: Vec<(PathBuf, (u32, u32))> = belonging(text, otherwise, &variables(ctx, bringing))
        .into_iter()
        .map(|(source, to)| {
            let beneath = source.strip_prefix("./").unwrap_or(&source);
            (directory.join(beneath), to)
        })
        .filter(|(source, _)| {
            sources.contains(source) && confined.rooted(source, directory, &project)
        })
        .collect();
    let journal = crate::app::targets::layout(ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    let data = ctx
        .settings
        .data_root
        .as_deref()
        .and_then(|data| Some((data, data.parent()?)))
        .filter(|(data, within)| confined.rooted(data, within, &journal));
    if roots.is_empty() && data.is_none() {
        return Ok(());
    }
    let made = made(ctx);
    let certificates = crate::certificate::declared::files(ctx);
    for (source, to) in &roots {
        let journalled = made
            .iter()
            .filter(|path| path.starts_with(source) && *path != source)
            .map(|path| (path.clone(), &journal));
        let written = WRITTEN
            .into_iter()
            .chain(certificates.iter().map(String::as_str))
            .flat_map(|file| to_file(source, file))
            .chain([source.clone()])
            .map(|path| (path, &project));
        for (path, record) in journalled.chain(written) {
            confined
                .handed(&path, directory, record, *to)
                .map_err(|fault| ungiven(&path, fault.message))?;
        }
    }
    let ours = data.filter(|(data, _)| made.iter().any(|path| path == data));
    if let Some((data, within)) = ours {
        let to = operated(ctx).unwrap_or(otherwise);
        let _ = confined.handed(data, within, &journal, to);
    }
    Ok(())
}

/// The user and group the services that take the library run as: the operator's `PUID` and
/// `PGID`, each falling back to who the stack directory's services run as; nothing where
/// neither names one.
pub(crate) fn operated(ctx: &Ctx) -> Option<(u32, u32)> {
    operated_with(ctx, None)
}

/// The same, once `change`, a setting and its value, is written.
pub(super) fn operated_with(ctx: &Ctx, change: Option<(&str, &str)>) -> Option<(u32, u32)> {
    let mut file = ctx
        .settings
        .env_file
        .as_deref()
        .and_then(|file| crate::config::store::read(file).ok())
        .unwrap_or_default();
    if let Some((key, value)) = change {
        file.set(key, value);
    }
    let owner = super::directory(ctx).as_deref().and_then(running_as);
    let ids =
        crate::project::entry::operated_ids(&|key: &str| file.get(key).map(str::to_owned), owner);
    (owner.is_some() || (ids.uid_set && ids.gid_set)).then_some((ids.uid, ids.gid))
}

/// The variables each service reads the ids it runs as from, by service, where its manifest
/// says it reads them from any: the stack's own, each installed plugin's, and `bringing`'s.
fn variables(ctx: &Ctx, bringing: Option<&Installed>) -> BTreeMap<String, IdVariables> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let register = crate::app::plugins::read_or_empty(ctx);
    let own = manifest
        .iter()
        .flat_map(|manifest| crate::project::written(manifest, register.installed()));
    let own = own.map(|service| {
        let user = UserMode::of(service.user_mode.as_ref(), false, service.posture);
        (service.id.clone(), user)
    });
    let brought = register.installed().iter().chain(bringing);
    let brought = brought
        .flat_map(|plugin| &plugin.services)
        .map(|placed| (placed.service.clone(), user_of(placed)));
    own.chain(brought)
        .filter_map(|(service, user)| Some((service, user.ids_in()?.clone())))
        .collect()
}

/// Whether lemonfiber keeps a file of its own in `source`, a directory mounted into a
/// service, or may not look whether it does.
pub(super) fn keeps_in(ctx: &Ctx, source: &Path) -> bool {
    WRITTEN
        .into_iter()
        .map(str::to_owned)
        .chain(crate::certificate::declared::files(ctx))
        .any(|file| {
            std::fs::symlink_metadata(source.join(file))
                .map_or_else(|why| why.kind() == ErrorKind::PermissionDenied, |_| true)
        })
}

/// Each directory on the way from `source` to `file` beneath it, and the file itself.
fn to_file(source: &Path, file: &str) -> Vec<PathBuf> {
    source
        .join(file)
        .ancestors()
        .take_while(|step| *step != source && step.starts_with(source))
        .map(Path::to_path_buf)
        .collect()
}

/// Every path the journal names as made by lemonfiber.
fn made(ctx: &Ctx) -> Vec<PathBuf> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| journal.changes().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|change| match change.kind {
            Kind::Made { path } => Some(PathBuf::from(path)),
            _ => None,
        })
        .collect()
}

/// The refusal of a start over `path`, which was not given to the user it belongs to.
fn ungiven(path: &Path, reason: String) -> Box<Problem> {
    let path = path.to_path_buf();
    Box::new(Failure::NotWritten { path, reason }.problem())
}

#[cfg(test)]
mod tests;
