//! Whether data that is already there is of a version the service about to start takes.
//!
//! A service that converts what an earlier version of it wrote, one way, says which version
//! it takes data from. Before anything opens that data, the version that wrote it is found,
//! and data older than that is refused with everything as it was: updating it is the
//! operator's act, on the server that wrote it, with a copy of it made first.
//!
//! **A version is found and never guessed.** The server running on that very directory says
//! it best, since one that runs has converted its data already; then what lemonfiber wrote
//! down as it started a service there; then the image of the container that stands on it.
//! Where the last two contradict each other, or none of the three says it, that is refused
//! as well. Data out of a backup of one service is of the release that backup notes.

pub(crate) mod bringing_back;
mod finding;
pub(crate) mod noting;
mod refusing;
pub(crate) mod taking_over;

pub(crate) use refusing::in_the_way;

use std::path::{Path, PathBuf};

use lemonfiber_manifest::version::{against, Standing};

use super::targets::plugin_config_dir;
use super::Ctx;
use crate::error::Problem;
use crate::plugin::{Installed, Placed};

/// What is found of the version that wrote the data a service would start on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Found {
    /// This version wrote it.
    Wrote(String),
    /// Two sources say two versions, and nothing runs that could say which.
    Contradicted {
        /// What lemonfiber wrote down.
        noted: String,
        /// What the container that stands on it runs.
        standing: String,
    },
    /// Nothing says it.
    Unsaid,
}

/// A service that would start on data it does not take, or on data of a version nothing says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Barred {
    /// The plugin that brings it.
    pub(crate) plugin: String,
    /// The service.
    pub(crate) service: String,
    /// What it is called in front of an operator.
    pub(crate) name: String,
    /// What is found of the version that wrote the data.
    pub(crate) found: Found,
    /// The oldest version whose data it takes.
    pub(crate) oldest: String,
    /// Whether lemonfiber ran the service that wrote the data, by its own record of it.
    pub(crate) ours: bool,
    /// The directory the data is in.
    pub(crate) directory: PathBuf,
}

/// Every service of `would` that says which data it takes and would start on other data than
/// that beneath `stack`, where `was` is the version of its plugin it replaces.
pub(crate) async fn barred(
    ctx: &Ctx,
    would: &Installed,
    was: Option<&Installed>,
    stack: &Path,
) -> Vec<Barred> {
    let mut barred = Vec::new();
    for placed in &would.services {
        let standing = was
            .iter()
            .flat_map(|was| &was.services)
            .find(|one| one.service == placed.service);
        barred.extend(one(ctx, (would, placed), standing, stack).await);
    }
    barred
}

/// `placed` of `would`, where it would start on data it does not take beneath `stack`.
async fn one(
    ctx: &Ctx,
    (would, placed): (&Installed, &Placed),
    standing: Option<&Placed>,
    stack: &Path,
) -> Option<Barred> {
    let data = placed.fields.data.as_ref()?;
    let directory = plugin_config_dir(stack, placed).filter(|at| holds(at))?;
    let found = finding::found(ctx, (placed, data), standing, &directory).await;
    let taken = matches!(&found, Found::Wrote(version)
        if matches!(against(version, &data.from), Standing::Same | Standing::Later));
    let ours = standing.is_some()
        || noting::noted(ctx).is_ok_and(|noted| noted.contains_key(&placed.service));
    (!taken).then(|| Barred {
        plugin: would.plugin.clone(),
        service: placed.service.clone(),
        name: placed.called().to_owned(),
        found,
        oldest: data.from.clone(),
        ours,
        directory,
    })
}

/// Whether anything is at `at`: a directory that cannot be read may hold data.
fn holds(at: &Path) -> bool {
    match std::fs::read_dir(at) {
        Ok(mut entries) => entries.next().is_some(),
        Err(why) => why.kind() != std::io::ErrorKind::NotFound,
    }
}

/// Nothing where every service of `would` takes the data it would start on beneath `stack`.
///
/// # Errors
///
/// The refusal, naming each service that does not, with how to go on.
pub(crate) async fn taken(
    ctx: &Ctx,
    would: &Installed,
    was: Option<&Installed>,
    stack: &Path,
) -> Result<(), Box<Problem>> {
    let barred = barred(ctx, would, was, stack).await;
    match refusing::refused(&barred) {
        Some(refusal) => Err(Box::new(refusal)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
