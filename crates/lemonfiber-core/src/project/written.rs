//! Telling a write of the project among what is journalled.

use super::FILE;

/// Whether a journalled change is a write of the project.
pub(crate) fn is_written(change: &crate::journal::Change) -> bool {
    match &change.kind {
        crate::journal::Kind::Rewritten { path, .. } | crate::journal::Kind::Made { path } => {
            std::path::Path::new(path).file_name() == Some(std::ffi::OsStr::new(FILE))
        }
        _ => false,
    }
}
