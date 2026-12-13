//! Taking back a region written into a file somebody else owns.

use std::path::{Path, PathBuf};

use super::refusing::Fault;
use super::Step;
use crate::ports::filesystem::Confined;

/// Take the region `owner` wrote under `key` out of the file at `path`, as `written` left
/// it, checked against the record beside `env_file`.
pub(super) fn withdrawn(
    confined: &dyn Confined,
    env_file: &Path,
    path: &str,
    key: &str,
    owner: &str,
    written: u32,
) -> Result<Step, Fault> {
    let record = crate::app::bounded::record_beside(env_file);
    match crate::app::bounded::withdraw(
        confined,
        Path::new(path),
        key,
        owner,
        written,
        Some(&record),
    ) {
        Ok(crate::app::bounded::Withdrawn::Done) => Ok(Step::Done),
        Ok(crate::app::bounded::Withdrawn::TheirsNow) => Ok(Step::TheirsNow(path.to_owned())),
        Err(reason) => Err(Fault::NotWithdrawn {
            path: PathBuf::from(path),
            reason,
        }),
    }
}
