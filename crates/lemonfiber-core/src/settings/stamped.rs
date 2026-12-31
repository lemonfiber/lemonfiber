//! When a file was last written, by which a reading of it is known to stand.

use std::path::Path;
use std::time::SystemTime;

/// When a file was last written and how long it is, or nothing where it is not there.
pub(crate) type Stamp = Option<(SystemTime, u64)>;

/// When the file at `path` was last written and how long it is.
pub(crate) fn stamp(path: &Path) -> Stamp {
    let found = std::fs::metadata(path).ok()?;
    Some((found.modified().ok()?, found.len()))
}
