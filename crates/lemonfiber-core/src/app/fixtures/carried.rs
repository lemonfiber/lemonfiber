//! An archive that is a directory: each service's tree where it lies in it.

use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use crate::held::Opening;

/// The part of an archive the services' own files are in.
const SERVICES: &str = "services";

/// The part lemonfiber's own configuration is in, which an archive holds first.
const CONFIGURATION: &str = "config";

/// Each service the directory `src` holds a tree of.
pub(super) fn served(src: &Path) -> BTreeSet<String> {
    let held = std::fs::read_dir(src.join(SERVICES));
    held.into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

/// What the directory `src` holds of lemonfiber's configuration and of the services, read as an
/// archive of it: an empty one where it holds neither.
pub(super) fn opening(src: &Path) -> Opening {
    let src = src.to_path_buf();
    Arc::new(move || {
        let mut packed = tar::Builder::new(Vec::new());
        for part in [CONFIGURATION, SERVICES] {
            let at = src.join(part);
            if at.is_dir() {
                packed.append_dir_all(part, &at)?;
            }
        }
        Ok(Box::new(Cursor::new(packed.into_inner()?)) as Box<dyn std::io::Read>)
    })
}
