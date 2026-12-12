//! Importing the authenticator metadata a browser's key is read against, and revoking
//! every device key it says a compromised model made.

use std::path::{Path, PathBuf};

use crate::app::Ctx;
use crate::error::{Diagnose, Problem};
use crate::instant::Instant;
use crate::journal::Kind;

use super::browsing::{older, unread};
use super::heard::{heard, imported, Heard, Revoked};
use super::{at, changed, journalled, nowhere, revoked};
use crate::device_keys::metadata::kept::{Kept, Said};
use crate::device_keys::metadata::{read_under, Metadata, ROOT};
use crate::device_keys::{authenticator, Held, Imported, Record};

/// What an import is journaled against.
const TARGET: &str = "authenticator-metadata";

/// Where this machine keeps the authenticator metadata imported, or nothing where it
/// keeps no configuration.
#[must_use]
pub fn metadata_at(ctx: &Ctx) -> Option<PathBuf> {
    crate::app::targets::beside_env(ctx, crate::config::paths::DEVICE_KEY_METADATA)
}

/// What the authenticator metadata kept says of itself, where one is kept.
///
/// # Errors
///
/// A [`Problem`] where the file kept cannot be read.
pub fn held(ctx: &Ctx) -> Result<Option<Held>, Box<Problem>> {
    let Some(path) = metadata_at(ctx) else {
        return Ok(None);
    };
    crate::settings::kept::read::<Said>(&path)
        .map(|said| said.held)
        .map_err(|failure| Box::new(failure.problem()))
}

/// The authenticator metadata kept, where one is and it reads.
///
/// # Errors
///
/// A [`Problem`] where the file kept cannot be read.
pub fn kept(ctx: &Ctx) -> Result<Option<Metadata>, Box<Problem>> {
    let Some(path) = metadata_at(ctx) else {
        return Ok(None);
    };
    crate::settings::kept::read::<Kept>(&path)
        .map(|kept| kept.metadata())
        .map_err(|failure| Box::new(failure.problem()))
}

/// Import `file` as the authenticator metadata, verified against the root the build
/// ships, replacing the file kept, then revoke every device key a model it says is
/// compromised made; or say what importing it would come to.
///
/// # Errors
///
/// A [`Problem`] where the file is not signed metadata, its signature or chain does not
/// verify, a certificate is outside its dates, it is older than the file kept, or the
/// file, the record or the journal cannot be read or written.
pub async fn import(ctx: &Ctx, file: &str) -> Result<Imported, Box<Problem>> {
    import_under(ctx, file, ROOT).await
}

/// Import `file` as [`import`] does, verified against `root`.
///
/// # Errors
///
/// As [`import`].
pub async fn import_under(ctx: &Ctx, file: &str, root: &[u8]) -> Result<Imported, Box<Problem>> {
    let now = ctx.seams.clock.now();
    let metadata = read_under(file, now, root).map_err(|why| Box::new(unread(why)))?;
    let (Some(path), Some(keys)) = (metadata_at(ctx), at(ctx)) else {
        return Err(Box::new(nowhere()));
    };
    let held = Held {
        serial: metadata.serial,
        next_update: metadata.next_update,
        imported: Instant::of(now),
    };
    let was = crate::settings::kept::read::<Said>(&path)
        .map_err(|failure| Box::new(failure.problem()))?;
    if let Some(was) = was.held.filter(|was| was.serial > metadata.serial) {
        return Err(Box::new(older(was.serial, metadata.serial)));
    }
    let compromised: Vec<String> = metadata
        .models
        .iter()
        .filter(|(_, model)| model.compromised())
        .map(|(aaguid, _)| authenticator::maker(aaguid))
        .collect();
    if ctx.dry_run {
        let standing = super::list(ctx).await?;
        return Ok(answered(
            &held,
            standing
                .keys
                .iter()
                .filter(|key| key.revoked.is_none() && compromised.contains(&key.app))
                .map(|key| key.name.clone())
                .collect(),
            true,
        ));
    }
    journalled(
        ctx,
        TARGET,
        Kind::DeviceKeyMetadataImported {
            serial: metadata.serial,
        },
    )?;
    crate::settings::kept::changed(&path, &mut |kept: &mut Kept| {
        file.trim().clone_into(&mut kept.file);
        kept.held = Some(held.clone());
        Ok(())
    })
    .map_err(|failure| Box::new(failure.problem()))?;
    let gone = revoke_made_by(ctx, &keys, &compromised).await?;
    let names: Vec<String> = gone.iter().map(|record| record.name.clone()).collect();
    imported(ctx, metadata.serial, &names).await;
    Ok(answered(&held, names, false))
}

/// Revoke every active device key in the record at `path` one of `makers` made, each
/// told as compromised.
async fn revoke_made_by(
    ctx: &Ctx,
    path: &Path,
    makers: &[String],
) -> Result<Vec<Record>, Box<Problem>> {
    let now = ctx.stamp();
    let (gone, journaled) = changed(ctx, path, |ctx, kept| {
        let gone: Vec<Record> = kept
            .keys
            .iter()
            .filter(|record| !record.is_revoked() && makers.contains(&record.app))
            .cloned()
            .collect();
        let journaled = revoked(ctx, kept, &gone, now);
        Ok((gone, journaled))
    })
    .await?;
    for record in &gone {
        heard(ctx, record, &Heard::Revoked(Revoked::Compromised)).await;
    }
    journaled.map(|()| gone)
}

/// What an import of the file `held` describes answers, having revoked `revoked`.
fn answered(held: &Held, revoked: Vec<String>, rehearsed: bool) -> Imported {
    Imported {
        serial: held.serial,
        next_update: held.next_update,
        imported: held.imported,
        revoked,
        rehearsed,
    }
}
