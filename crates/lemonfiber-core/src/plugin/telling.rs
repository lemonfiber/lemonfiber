//! What two versions of one plugin are called where they are named to a reader.
//!
//! A plugin's copy can move to another release of its program while the plugin's own version
//! number stays. Every text about an update or its undo takes its versions from here.

use super::installed::{Installed, Placed};

/// How much of a digest is said.
const SAID: usize = 12;

/// What `one` and `other`, two versions of one plugin, are each called: their version numbers
/// where those differ, and otherwise the number with what tells them apart.
///
/// That is the release of the first service both have on another image: the plugin's own
/// before any other, and an adapter only where no other service moved. A service at one
/// release on two builds is told by the build's tag, and under one tag by the image's digest.
/// Where no service moved it is the digest of the plugin's own files. Two records alike in
/// all of it are one version, called by its number.
#[must_use]
pub(crate) fn told_apart(one: &Installed, other: &Installed) -> (String, String) {
    let called = (one.version.clone(), other.version.clone());
    if one.version != other.version {
        return called;
    }
    let apart = services(one, other)
        .into_iter()
        .find_map(|(one, other)| moved(one, other))
        .or_else(|| files(one, other));
    let with = |number: String, what: &str| format!("{number} ({what})");
    match apart {
        Some((was, is)) => (with(called.0, &was), with(called.1, &is)),
        None => called,
    }
}

/// Each service `one` and `other` both have, as each has it: the one the plugin is named for
/// first, and the adapters last.
fn services<'a>(one: &'a Installed, other: &'a Installed) -> Vec<(&'a Placed, &'a Placed)> {
    let as_other = |placed: &Placed| {
        let mut services = other.services.iter();
        services.find(|own| own.service == placed.service)
    };
    let mut both: Vec<(&Placed, &Placed)> = one
        .services
        .iter()
        .filter_map(|placed| Some((placed, as_other(placed)?)))
        .collect();
    both.sort_by_key(|(placed, _)| (placed.fronts.is_some(), placed.service != one.plugin));
    both
}

/// What tells a service as `one` has it from itself as `other` does, where its image moved.
fn moved(one: &Placed, other: &Placed) -> Option<(String, String)> {
    let releases = (running(one), running(other));
    if release(one) != release(other) {
        return Some(releases);
    }
    if one.tag != other.tag {
        let with = |running: String, tag: &str| format!("{running}, build {tag}");
        return Some((with(releases.0, &one.tag), with(releases.1, &other.tag)));
    }
    let with = |running: String, digest: &str| format!("{running}, image {}", short(digest));
    (one.digest != other.digest).then(|| {
        (
            with(releases.0, &one.digest),
            with(releases.1, &other.digest),
        )
    })
}

/// What tells the files of `one` from those of `other`, where both records say what they were
/// and they differ.
fn files(one: &Installed, other: &Installed) -> Option<(String, String)> {
    let digests = [(&one.tree, &other.tree), (&one.manifest, &other.manifest)];
    digests
        .into_iter()
        .find(|(one, other)| !one.is_empty() && !other.is_empty() && one != other)
        .map(|(one, other)| {
            let said = |digest: &str| format!("plugin files {}", short(digest));
            (said(one), said(other))
        })
}

/// The program of `placed` with its release.
fn running(placed: &Placed) -> String {
    let name = if placed.name.is_empty() {
        &placed.service
    } else {
        &placed.name
    };
    format!("{name} {}", release(placed))
}

/// The release of the program `placed` runs: the one its image is built on, or the image's own
/// tag where its manifest names none.
fn release(placed: &Placed) -> &str {
    let built_on = placed.built_on.as_ref();
    built_on.map_or(placed.tag.as_str(), |one| one.release.as_str())
}

/// The start of `digest`, without the name of its algorithm.
fn short(digest: &str) -> String {
    let hex = digest.split_once(':').map_or(digest, |(_, hex)| hex);
    hex.chars().take(SAID).collect()
}

#[cfg(test)]
mod tests;
