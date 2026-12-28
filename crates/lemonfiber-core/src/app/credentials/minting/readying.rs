//! What a replacement of a minted secret needs before it is written: the files that name it
//! worked out, and everything that reads one stopped.

use std::path::{Path, PathBuf};

use crate::app::engine::Claim;
use crate::app::scheduled::{rested, Rested};
use crate::app::Ctx;
use crate::journal::{Change, Kind};
use crate::plugin::program::Starting;
use crate::plugin::Installed;
use crate::ports::filesystem::Beneath;

/// What a starting file holds once it is replaced: the service it is of, where it is and
/// its bytes.
pub(super) type Rewritten = (String, PathBuf, Vec<u8>);

/// `value` held as `installed`'s `secret`, with each starting file that names it worked out
/// for `value` and not yet written, and every running service that reads one stopped, those
/// inside its network with it: the files, what was stopped and is to be started again, and
/// each run-and-exit service that reads one kept from running until that is dropped.
///
/// The files are read once before anything stops, so one whose line is gone interrupts
/// nothing, and again once their services have, which may write them as they stop.
///
/// # Errors
///
/// Why not, with the old value in force and everything stopped started again.
pub(super) async fn readied(
    ctx: &Ctx,
    claim: &Claim,
    installed: &Installed,
    (stack, kept): (&Path, &Path),
    (secret, value): (&str, &str),
) -> Result<(Vec<Rewritten>, Vec<String>, Rested), String> {
    let found = rewritten(ctx, installed, stack, kept, secret, value)?;
    let owners: Vec<String> = found.iter().map(|(service, ..)| service.clone()).collect();
    let resting = rested(ctx, claim, super::super::OPERATION, Some(&owners)).await;
    let resting = resting.map_err(|going| going.summary)?;
    let stopped = crate::app::project::running_with_insiders(ctx, &owners).await?;
    if stopped.is_empty() {
        let files = rewritten(ctx, installed, stack, kept, secret, value)?;
        held_anew(ctx, installed, (secret, value), &files)?;
        return Ok((files, stopped, resting));
    }
    ctx.narrator
        .say(&format!(
            "replacing {} {secret} stops {} while it is written",
            installed.plugin,
            stopped.join(", ")
        ))
        .await;
    let held = crate::settings::paused(ctx, &stopped)
        .await
        .and_then(|()| rewritten(ctx, installed, stack, kept, secret, value))
        .and_then(|files| {
            held_anew(ctx, installed, (secret, value), &files)?;
            Ok(files)
        });
    match held {
        Ok(files) => Ok((files, stopped, resting)),
        Err(why) => {
            let down = crate::settings::resumed(ctx, &stopped, &stopped).await;
            Err(std::iter::once(why)
                .chain(down.iter().map(|(service, why)| {
                    format!("{service}: {}", crate::settings::unrisen(service, why))
                }))
                .collect::<Vec<_>>()
                .join("; "))
        }
    }
}

/// Each seeded starting file of `installed` kept at `kept` that names `secret`, with the
/// new value where the old one stands in `stack`, by its service and where it is; or why
/// one cannot be.
fn rewritten(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    kept: &Path,
    secret: &str,
    value: &str,
) -> Result<Vec<Rewritten>, String> {
    let mut files = Vec::new();
    for placed in &installed.services {
        let templates = crate::plugin::program::shipped(Some(Starting {
            root: kept,
            service: &placed.service,
        }))?;
        for (path, template) in templates {
            let at = crate::plugin::configuration(stack, &placed.service).join(&path);
            let current = match ctx.seams.confined.read(&at, stack) {
                Beneath::Read(text) => text,
                Beneath::Absent => return Err(format!("{} is not there", at.display())),
                Beneath::Escaped => {
                    return Err(format!("{} is reached through a link", at.display()))
                }
            };
            let replaced = crate::plugin::seeding::replaced(
                &template,
                current.as_bytes(),
                secret,
                value,
                ctx.seams.random.as_ref(),
            )
            .map_err(|why| format!("{}: {why}", at.display()))?;
            if let Some(bytes) = replaced {
                files.push((placed.service.clone(), at, bytes));
            }
        }
    }
    Ok(files)
}

/// Hold `value` as `installed`'s `secret`, journalled by the fingerprints of the value it
/// replaces and of itself, with each of `files` about to be written with it, by its
/// checksum alone, so the record of every file stands before the file is written.
fn held_anew(
    ctx: &Ctx,
    installed: &Installed,
    (secret, value): (&str, &str),
    files: &[Rewritten],
) -> Result<(), String> {
    let at = crate::settings::secrets_at(ctx)
        .zip(crate::app::targets::layout(ctx))
        .ok_or_else(|| crate::config::store::Failure::Nowhere.to_string())?;
    let (secrets, paths) = at;
    let name = crate::settings::named(&installed.plugin, secret);
    let stamp = ctx.stamp();
    let operation = crate::plugin::owner(&installed.plugin);
    let keeping = [crate::settings::Keeping {
        name: &name,
        value,
        from: crate::settings::Source::Minted,
        at: ctx.seconds(),
    }];
    crate::settings::kept(&secrets, &keeping, ctx.seams.random.as_ref(), &|replaced| {
        let seeded = files.iter().map(|(_, path, bytes)| Change {
            at: stamp,
            operation: operation.clone(),
            target: path.display().to_string(),
            kind: Kind::Seeded {
                path: path.display().to_string(),
                plugin: installed.plugin.clone(),
                secret: secret.to_owned(),
                written: crate::materialised::checksum(bytes),
            },
        });
        let changes: Vec<Change> = replaced
            .iter()
            .map(|one| Change {
                at: stamp,
                operation: operation.clone(),
                target: one.name.clone(),
                kind: Kind::Secret {
                    name: one.name.clone(),
                    from: crate::settings::Source::Minted.as_str().to_owned(),
                    previous: one.previous.clone(),
                    current: one.current.clone(),
                    filed: None,
                },
            })
            .chain(seeded)
            .collect();
        crate::app::recover::journalled(&paths.journal(), &changes)
    })
    .map_err(|failure| failure.to_string())
}
