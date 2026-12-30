//! Whether a service takes the data a backup of it alone holds, by the release the backup
//! notes, and that release written down as its data comes back.

use std::path::Path;

use lemonfiber_manifest::version::{against, Standing};

use super::finding::is_one;
use super::noting::{self, Replaced, Started};
use super::refusing::LOST;
use crate::app::{plugins, Ctx};
use crate::backup::{Manifest, Release, Scope};
use crate::error::codes::plugin::{DATA_TOO_OLD, DATA_UNDATED};
use crate::error::{Problem, Remedy, State};

/// Nothing where the one service `manifest` holds takes the data in it, and nothing where
/// `manifest` holds more than one: that brings back what wrote each of them as well.
///
/// # Errors
///
/// The refusal, where the release `manifest` notes is older than the service takes or it notes
/// none, and where the record of what is installed cannot be read, unless that note says the
/// stack brought the service.
pub(crate) fn taken(ctx: &Ctx, archive: &Path, manifest: &Manifest) -> Result<(), Box<Problem>> {
    let Scope::Service { name } = &manifest.scope else {
        return Ok(());
    };
    let release = noted(manifest, name);
    let register = match plugins::read(ctx) {
        Ok(register) => register,
        Err(_) if release.is_some_and(|one| one.plugin.is_none()) => return Ok(()),
        Err(unread) => return Err(unread),
    };
    let services = register.installed().iter().flat_map(|one| &one.services);
    let Some((placed, data)) = services
        .filter(|placed| placed.service == *name)
        .find_map(|placed| Some((placed, placed.fields.data.as_ref()?)))
    else {
        return Ok(());
    };
    let called = placed.called();
    match release.map(|release| release.called.as_str()) {
        Some(version) if is_one(version) => match against(version, &data.from) {
            Standing::Same | Standing::Later => Ok(()),
            Standing::Earlier | Standing::Untellable => {
                Err(Box::new(too_old(archive, called, version, &data.from)))
            }
        },
        Some(_) | None => Err(Box::new(undated(archive, called))),
    }
}

/// Write down the release `manifest` notes of the one service it holds, whose data is about to
/// come back, or that nothing says one, and answer what was written over, where anything was.
///
/// # Errors
///
/// Where what is written down cannot be read or written.
pub(crate) fn noting_it(ctx: &Ctx, manifest: &Manifest) -> Result<Option<Replaced>, Box<Problem>> {
    match &manifest.scope {
        Scope::Service { name } => {
            let coming = noted(manifest, name).and_then(Started::noted);
            noting::replaced(ctx, name, coming)
        }
        Scope::WholeStack | Scope::Existing { .. } => Ok(None),
    }
}

/// The release `manifest` notes of the service `name`.
fn noted<'a>(manifest: &'a Manifest, name: &str) -> Option<&'a Release> {
    manifest.releases.iter().find(|one| one.service == name)
}

/// What a restore changes nothing of, whatever it is refused for.
const UNTOUCHED: &str = "Nothing was changed, and what runs goes on running.";

/// The refusal of the data of `name` in `archive`, which `version` wrote, older than `oldest`.
fn too_old(archive: &Path, name: &str, version: &str, oldest: &str) -> Problem {
    Problem::new(
        DATA_TOO_OLD,
        format!(
            "This backup holds the data of {name} {version}, and this {name} takes data from \
             {oldest} on"
        ),
        format!(
            "{UNTOUCHED} This version cannot take that data over. Without that data, {LOST} The \
             household's own files are not touched, and the data stays in {}, which is left as \
             it is.",
            archive.display()
        ),
        Remedy::new(format!(
            "Restore a backup of the whole stack from that time instead, which brings back the \
             {name} that wrote the data with it"
        ))
        .with_detail("lemonfiber restore"),
    )
    .in_state(State::Guided)
}

/// The refusal of the data of `name` in `archive`, which notes no version of it.
fn undated(archive: &Path, name: &str) -> Problem {
    Problem::new(
        DATA_UNDATED,
        format!(
            "This backup does not tell which version of {name} wrote its data, so {name} alone \
             cannot be put back from it"
        ),
        format!(
            "{UNTOUCHED} {name} converts what an earlier version of it wrote, one way, and may \
             not take this data. It stays in {}, which is left as it is.",
            archive.display()
        ),
        Remedy::new(format!(
            "Restore a backup of the whole stack instead, which brings back the {name} that \
             wrote the data with it"
        ))
        .with_detail("lemonfiber restore"),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
