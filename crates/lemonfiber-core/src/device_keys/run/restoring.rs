//! What a restore does to the device keys: none stands after it, since each was registered to
//! an install the backup knows nothing of.

use std::path::Path;

use crate::app::Ctx;
use crate::config::store::Failure;
use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::journal::Kind;

use super::super::{Kept, Record};
use super::heard::{heard, Heard, Revoked};
use super::journalled;

/// Hold every device key revoked in the file at `copy`, which a restore begun at `now` is to put
/// in the place of the one at `today`, made from today's where the copy has none. Answers each
/// that stands until then.
///
/// # Errors
///
/// A [`Problem`] where either file is there and cannot be read, or the copy cannot be written.
pub(crate) fn spent(today: &Path, copy: &Path, now: Instant) -> Result<Vec<Record>, Box<Problem>> {
    let standing = read(today)?;
    let Some(mut kept) = read(copy)?.or_else(|| standing.clone()) else {
        return Ok(Vec::new());
    };
    let standing = standing.unwrap_or_default();
    let is_new = |record: &&Record| standing.holding(&record.fingerprint).is_none();
    let gone: Vec<Record> = standing
        .keys
        .iter()
        .chain(kept.keys.iter().filter(is_new))
        .filter(|record| !record.is_revoked())
        .cloned()
        .collect();
    for record in &mut kept.keys {
        record.revoked.get_or_insert(now);
    }
    crate::settings::kept::written(copy, &kept).map_err(|why| refused(&why))?;
    Ok(gone)
}

/// The device keys kept at `path`, or nothing where no file is.
fn read(path: &Path) -> Result<Option<Kept>, Box<Problem>> {
    if matches!(path.try_exists(), Ok(false)) {
        return Ok(None);
    }
    crate::settings::kept::read(path)
        .map(Some)
        .map_err(|why| refused(&why))
}

/// The refusal over a record of device keys that could not be read or written, as `failure` says.
fn refused(failure: &Failure) -> Box<Problem> {
    Box::new(failure.problem())
}

/// Journal each device key of `gone` as revoked by a restore that has landed, and tell the
/// operator of it.
///
/// # Errors
///
/// A [`Problem`] where the journal cannot be written; each is told of all the same.
pub(crate) async fn restored(ctx: &Ctx, gone: &[Record]) -> Result<(), Box<Problem>> {
    let mut journaled = Ok(());
    for record in gone {
        let name = record.name.clone();
        journaled = journaled.and(journalled(
            ctx,
            &record.name,
            Kind::DeviceKeyRevoked { name },
        ));
        heard(ctx, record, &Heard::Revoked(Revoked::Restored)).await;
    }
    journaled
}
