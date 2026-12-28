//! The backups made before lemonfiber was removed, which retention passes over.
//!
//! A new install finds them in the directory it keeps its own in, and counted among its
//! own they are the oldest and the first to be pruned. So a removal notes the newest there
//! is, and retention leaves each one noted until the operator removes it or a restore of
//! everything has put this machine back.

use std::collections::BTreeSet;
use std::io::{ErrorKind, Result, Write};
use std::path::Path;

/// The file in the backups directory that names each archive noted, one to a line.
pub const NOTED: &str = "kept-from-before-a-removal.txt";

/// The name of each archive noted in `dir`.
///
/// # Errors
///
/// What the platform said where the note is there and cannot be read.
pub(crate) fn spared(dir: &Path) -> Result<BTreeSet<String>> {
    match std::fs::read_to_string(dir.join(NOTED)) {
        Ok(noted) => Ok(noted.lines().map(str::to_owned).collect()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(error) => Err(error),
    }
}

/// Note the archive called `name` in `dir` as one retention leaves.
///
/// # Errors
///
/// What the platform said where the note could not be read or added to.
pub(crate) fn note(dir: &Path, name: &str) -> Result<()> {
    if spared(dir)?.contains(name) {
        return Ok(());
    }
    let at = dir.join(NOTED);
    lemonfiber_platform::fs::prepared(&at, lemonfiber_platform::fs::SHARED_FILE)?;
    let mut noted = std::fs::File::options().append(true).open(at)?;
    noted.write_all(format!("{name}\n").as_bytes())?;
    noted.sync_all()
}

/// Count every archive in `dir` again, once a restore of everything has put this machine
/// back. A note that stays where it could not be removed only keeps an archive longer.
pub(crate) fn settled(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(NOTED));
}
