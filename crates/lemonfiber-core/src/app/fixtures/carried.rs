//! An archive that is a directory: each service's tree where it lies in it.

use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use crate::held::Opening;

/// The part of an archive the services' own files are in.
const SERVICES: &str = "services";

/// Each service the directory `src` holds a tree of.
pub(super) fn served(src: &Path) -> BTreeSet<String> {
    let held = std::fs::read_dir(src.join(SERVICES));
    held.into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

/// What the directory `src` holds of the services, read as an archive of it.
pub(super) fn opening(src: &Path) -> Opening {
    let at = src.join(SERVICES);
    Arc::new(move || {
        let mut packed = tar::Builder::new(Vec::new());
        packed.append_dir_all(SERVICES, &at)?;
        Ok(Box::new(Cursor::new(packed.into_inner()?)) as Box<dyn std::io::Read>)
    })
}
