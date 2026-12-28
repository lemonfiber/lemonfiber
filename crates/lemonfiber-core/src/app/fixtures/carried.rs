//! An archive that is a directory: each area's tree where it lies in it.

use std::path::{Path, PathBuf};

/// Put each of `targets` the directory `src` holds back in place of what is there.
pub(super) fn back(src: &Path, targets: &[(String, PathBuf)]) {
    for (within, target) in targets {
        let beneath: PathBuf = Path::new(within).components().skip(1).collect();
        let (from, into) = (src.join(within), target.join(beneath));
        if from.is_dir() {
            let _ = std::fs::remove_dir_all(&into);
            tree(&from, &into);
        }
    }
}

/// Copy what is beneath `from` into `into`.
fn tree(from: &Path, into: &Path) {
    let _ = std::fs::create_dir_all(into);
    for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let (at, to) = (entry.path(), into.join(entry.file_name()));
        if at.is_dir() {
            tree(&at, &to);
        } else {
            let _ = std::fs::copy(&at, to);
        }
    }
}
