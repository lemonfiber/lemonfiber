//! Writing a plugin's starting files and an adapter's `upstream.json`, each secret they
//! name filled from the secret store, beneath the stack directory through no link.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::error::Problem;
use crate::instant::Instant;
use crate::plugin::seeding::{shipped, Shipped};
use crate::plugin::{configuration, Installed, Lands};
use crate::ports::filesystem::Readable;

use super::super::super::{project, Ctx};
use super::super::kept;
use super::{recorded_making, unwritable};

/// Said where the files a service first starts with were not kept.
const UNKEPT: &str = "the files it first starts with were not kept when it was installed";

/// Write a starting file holding `bytes`, each secret it names written as the secret store
/// holds it for the plugin, readable by its owner alone where it names one.
pub(super) fn starting(
    ctx: &Ctx,
    recording: (&str, Instant, &Path),
    stack: &Path,
    path: &Path,
    bytes: &[u8],
    seeded: bool,
) -> Result<(), Box<Problem>> {
    let bytes = crate::plugin::seeding::written(
        bytes,
        &holding(ctx, recording.0),
        ctx.seams.random.as_ref(),
    )
    .map_err(|why| Box::new(unwritable(path, &why)))?;
    made_confined(ctx, recording, stack, path, &bytes, readable(seeded))
}

/// Write an adapter's `upstream.json`, each of `fields` with its secret's value as the
/// secret store holds it for the plugin, an `awaited` secret it holds none of left out.
pub(super) fn upstream(
    ctx: &Ctx,
    recording: (&str, Instant, &Path),
    stack: &Path,
    path: &Path,
    (fields, awaited): (&BTreeMap<String, String>, &BTreeSet<String>),
) -> Result<(), Box<Problem>> {
    let text = crate::plugin::seeding::upstream(fields, awaited, &holding(ctx, recording.0))
        .map_err(|why| Box::new(unwritable(path, &why)))?;
    made_confined(
        ctx,
        recording,
        stack,
        path,
        text.as_bytes(),
        Readable::Owner,
    )
}

/// The value the secret store holds for each of `plugin`'s secrets, by its id.
fn holding(ctx: &Ctx, plugin: &str) -> impl Fn(&str) -> Option<String> {
    let secrets = crate::settings::Stores::of(ctx).secrets;
    let plugin = plugin.to_owned();
    move |secret: &str| {
        secrets
            .value(&crate::settings::named(&plugin, secret))
            .map(str::to_owned)
    }
}

/// Write one file beneath `stack` that a plugin's service reads, readable as `readable`
/// says, through no link on the way to it, since the directory is one its container
/// writes.
fn made_confined(
    ctx: &Ctx,
    recording: (&str, Instant, &Path),
    stack: &Path,
    path: &Path,
    content: &[u8],
    readable: Readable,
) -> Result<(), Box<Problem>> {
    recorded_making(recording, path, false)?;
    ctx.seams
        .confined
        .written(path, stack, content, readable)
        .map_err(|fault| Box::new(unwritable(path, &fault.message)))
}

/// The files `service` of `installed` first starts with, from the source kept when it was
/// installed.
///
/// # Errors
///
/// Why they cannot be read, where none was kept among them.
pub(crate) fn first_files(
    ctx: &Ctx,
    installed: &Installed,
    service: &str,
) -> Result<Vec<Shipped>, String> {
    let kept = kept::root(ctx, &installed.plugin).ok_or_else(|| UNKEPT.to_owned())?;
    let shipped = shipped([service], &kept)?;
    if shipped.is_empty() {
        return Err(UNKEPT.to_owned());
    }
    Ok(shipped)
}

/// Lay `files` in the directory `installed`'s service starts from beneath `stack`, made where
/// it is not there, each secret they name written as the secret store holds it. What is there
/// already is left, and nothing is journalled: the service is put back at its first start, not
/// changed.
///
/// # Errors
///
/// Why one could not be written.
pub(crate) fn laid(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    files: Vec<Shipped>,
) -> Result<(), String> {
    let confined = ctx.seams.confined.as_ref();
    let roots: BTreeSet<PathBuf> = files
        .iter()
        .map(|file| configuration(stack, &file.service))
        .collect();
    for root in &roots {
        confined
            .made(root, stack, Readable::Shared)
            .map_err(|fault| fault.message)?;
    }
    let holding = holding(ctx, &installed.plugin);
    for write in crate::plugin::seeding::starting(files, stack, &|at| at.exists()) {
        let Lands::Starting { bytes, seeded } = write.lands else {
            continue;
        };
        let bytes = crate::plugin::seeding::written(&bytes, &holding, ctx.seams.random.as_ref())?;
        confined
            .written(&write.path, stack, &bytes, readable(seeded))
            .map_err(|fault| fault.message)?;
    }
    let project = project::held(ctx).unwrap_or_default();
    let roots: Vec<PathBuf> = roots.into_iter().collect();
    project::given(ctx, (stack, &project), &roots, Some(installed)).map_err(|why| why.summary)
}

/// Who may read a starting file that names a secret where `seeded`.
const fn readable(seeded: bool) -> Readable {
    if seeded {
        Readable::Owner
    } else {
        Readable::Shared
    }
}
