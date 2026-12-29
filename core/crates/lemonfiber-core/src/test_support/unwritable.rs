//! The directory a run keeps its baseline in, made unwritable for as long as a test holds it.

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

/// The directory a run keeps its baseline in, unwritable while this is held and writable
/// again when it is dropped, whichever way the test ends.
pub(crate) struct Unwritable(Option<PathBuf>);

impl Unwritable {
    /// The directory `ctx` keeps its baseline in, made unwritable.
    pub(crate) fn beside(ctx: &crate::app::Ctx) -> Self {
        let kept = crate::app::targets::beside_env(ctx, crate::config::paths::BASELINE);
        let unwritable = Self(
            kept.as_deref()
                .and_then(Path::parent)
                .map(Path::to_path_buf),
        );
        unwritable.set(0o555);
        unwritable
    }

    /// Give the directory `mode`.
    fn set(&self, mode: u32) {
        if let Some(directory) = &self.0 {
            let _ = std::fs::set_permissions(directory, std::fs::Permissions::from_mode(mode));
        }
    }
}

impl Drop for Unwritable {
    fn drop(&mut self) {
        self.set(0o755);
    }
}
