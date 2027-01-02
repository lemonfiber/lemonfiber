//! What an archive that carries its files holds: a directory, each item's tree where it lies.

use std::path::{Path, PathBuf};

use crate::archive::Found;
use crate::backup::Item;

/// What `item` holds to copy, as the disk says.
pub(super) fn found(item: &Item) -> Found {
    if !item.source.exists() {
        return Found::Absent;
    }
    let left_out: Vec<PathBuf> = item
        .left_out
        .iter()
        .map(|path| item.source.join(path))
        .collect();
    if any_file(&item.source, &left_out) {
        Found::Held
    } else {
        Found::Empty
    }
}

/// Whether a file lies anywhere beneath `at`, but what `left_out` names.
fn any_file(at: &Path, left_out: &[PathBuf]) -> bool {
    std::fs::read_dir(at)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !left_out.contains(path))
        .any(|path| !path.is_dir() || any_file(&path, left_out))
}

/// Copy each of `items` into the directory `dest`.
pub(super) fn out(dest: &Path, items: &[Item]) {
    let _ = std::fs::create_dir_all(dest);
    for item in items.iter().filter(|item| item.source.is_dir()) {
        let left_out: Vec<PathBuf> = item
            .left_out
            .iter()
            .map(|path| item.source.join(path))
            .collect();
        tree(&item.source, &dest.join(&item.archive_path), &left_out);
    }
}

/// Put each of `targets` the directory `src` holds back in place of what is there.
pub(super) fn back(src: &Path, targets: &[(String, PathBuf)]) {
    for (within, target) in targets {
        let beneath: PathBuf = Path::new(within).components().skip(1).collect();
        let (from, into) = (src.join(within), target.join(beneath));
        if from.is_dir() {
            let _ = std::fs::remove_dir_all(&into);
            tree(&from, &into, &[]);
        }
    }
}

/// Copy what is beneath `from` into `into`, but what `left_out` names.
fn tree(from: &Path, into: &Path, left_out: &[PathBuf]) {
    let _ = std::fs::create_dir_all(into);
    for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let (at, to) = (entry.path(), into.join(entry.file_name()));
        if left_out.contains(&at) {
            continue;
        }
        if at.is_dir() {
            tree(&at, &to, left_out);
        } else {
            let _ = std::fs::copy(&at, to);
        }
    }
}
