//! Where a mount may come from and where it may land.

use super::{Mount, DATA};

/// What is wrong with `path` as a target inside a container, if anything.
pub(super) fn target(path: &str, takes_data: bool) -> Option<&'static str> {
    if !path.starts_with('/') || path == "/" || path.contains("..") || !is_plain(path) {
        return Some(
            "is not one plain absolute path: not the root, with no \"..\", in letters, digits \
             and \"._/-\" alone",
        );
    }
    let in_data = path == DATA || path.starts_with(&format!("{DATA}/"));
    (takes_data && in_data).then_some("is inside the data mount")
}

/// Whether `path` is a target inside a container a service may mount at: one plain
/// absolute path, not the root, and outside the data mount where it takes data.
#[must_use]
pub fn is_target(path: &str, takes_data: bool) -> bool {
    target(path, takes_data).is_none()
}

/// Whether the source `path` lies inside the source `other`, and is not it.
#[must_use]
pub fn lies_inside(path: &str, other: &str) -> bool {
    path.len() > other.len()
        && path.starts_with(other)
        && path.as_bytes().get(other.len()) == Some(&b'/')
}

/// Whether a mount of `all` other than the one at `index` comes from that one's source.
#[must_use]
pub fn shares_a_source(all: &[Mount], index: usize) -> bool {
    all.get(index).is_some_and(|mount| {
        all.iter()
            .enumerate()
            .any(|(other, one)| other != index && one.from == mount.from)
    })
}

/// Whether `path` is a mount source: a plain relative path inside the service's own mount
/// tree, with no empty, `.` or `..` step.
#[must_use]
pub fn is_source(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && is_plain(path)
        && path
            .split('/')
            .all(|step| !step.is_empty() && step != "." && step != "..")
}

/// The one of `mounts`, a service's own, `path` lies beneath, where it does: a path the service
/// says it rebuilds is then in its mount tree, and in its configuration directory otherwise.
#[must_use]
pub fn beneath<'a>(mounts: &'a [Mount], path: &str) -> Option<&'a Mount> {
    mounts
        .iter()
        .find(|mount| path == mount.from || lies_inside(path, &mount.from))
}

/// The directory of a service's own mount tree lemonfiber keeps the pictures of a dashboard
/// in.
pub const PICTURES: &str = "pictures";

/// The file beside it lemonfiber leaves while a running dashboard has pictures it was not
/// started again over.
pub const PICTURES_OWED: &str = "pictures-owed";

/// Whether the source `path` is, or lies inside, what lemonfiber keeps in the mount tree of
/// a service it gives pictures.
#[must_use]
pub fn holds_pictures(path: &str) -> bool {
    [PICTURES, PICTURES_OWED]
        .iter()
        .any(|kept| path == *kept || lies_inside(path, kept))
}

/// Whether `text` is written only in letters, digits, `.`, `_`, `/` and `-`.
#[must_use]
pub fn is_plain(text: &str) -> bool {
    text.chars()
        .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '.' | '_' | '/' | '-'))
}
