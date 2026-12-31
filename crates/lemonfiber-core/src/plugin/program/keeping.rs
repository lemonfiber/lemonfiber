//! A copy of a service's starting files that stays: made among lemonfiber's own files, through
//! the platform's walk like everything there.

use std::path::Path;

use lemonfiber_platform::fs;

use super::throwaway::{held, unmade, Starting};

/// Keep a copy of a service's starting files beneath `root`, where they are found as
/// [`Starting`] finds a plugin's own, in place of any copy kept there before; nothing where that
/// one cannot be taken away.
pub(crate) fn keep(from: Starting<'_>, root: &Path) -> Result<(), String> {
    let files = held(Some(from))?;
    let into = Starting {
        root,
        service: from.service,
    }
    .at();
    fs::remove_whole(&into)
        .and_then(|()| fs::shared_directory(&into))
        .and_then(|()| {
            files
                .iter()
                .try_for_each(|(path, bytes)| put(&into.join(path), bytes))
        })
        .map_err(|why| unmade(&into, &why))
}

/// `bytes` written at `at`, its directory made where it is not there.
fn put(at: &Path, bytes: &[u8]) -> std::io::Result<()> {
    at.parent()
        .map_or(Ok(()), fs::shared_directory)
        .and_then(|()| fs::write_shared(at, bytes))
}
