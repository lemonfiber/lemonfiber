//! The releases an adapter lists, held to what its plugin pins: by an install, and by a
//! check of its recordings before it asks the adapter any case.

use lemonfiber_contract::adapter::About;

use super::Placed;

/// Every way the releases `about` lists depart from what the plugin of `placed` pins for
/// `upstream`, the service it answers for: a release at the digest that upstream is pinned
/// by and none at any other, since that digest is the one its recordings were taken from.
///
/// A service that speaks for itself is its own upstream, and an image cannot name its own
/// digest, so it may list no release; one it does list is held to its own pin. Where the
/// upstream is built on another's image, the release listed at its pin is the release it
/// was built from.
pub(crate) fn unlisted(about: &About, placed: &Placed, upstream: Option<&Placed>) -> Vec<String> {
    let mut faults = Vec::new();
    if let Some(upstream) = upstream.filter(|upstream| {
        placed.fronts.is_some()
            && !about
                .releases
                .iter()
                .any(|release| release.digest == upstream.digest)
    }) {
        faults.push(format!(
            "it lists no release recorded at {}, the digest {} is pinned by",
            upstream.digest, upstream.service
        ));
    }
    faults.extend(about.releases.iter().filter_map(|release| {
        let pinned = upstream.filter(|pinned| pinned.digest != release.digest)?;
        Some(format!(
            "it lists release {} at {}, and its recordings were taken from {} alone",
            release.version, release.digest, pinned.digest
        ))
    }));
    faults.extend(upstream.and_then(|upstream| {
        let built_on = upstream.built_on.as_ref()?;
        about
            .releases
            .iter()
            .find(|release| {
                release.digest == upstream.digest && release.version != built_on.release
            })
            .map(|release| {
                format!(
                    "it lists release {} at {}, and {} is built on {} {}",
                    release.version,
                    release.digest,
                    upstream.service,
                    built_on.image,
                    built_on.release
                )
            })
    }));
    faults
}
