//! The media servers a choice of one stands in for: each other one that serves something
//! watched and whose media all go on being served to the household.

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_manifest::{Bind, Manifest};

use super::curating::files;
use super::settling::claimants;
use crate::door::SHELF_MEDIA;
use crate::plugin::first_party::TRUSTED;
use crate::plugin::{Installed, Placed, Reached};

/// One media server here.
struct Server<'a> {
    /// The media it serves.
    media: &'a [String],
    /// Whether it serves something watched, so it stands behind the guard where it is chosen.
    watched: bool,
    /// Whether the household reaches it with no guard in front of it.
    by_itself: bool,
}

/// Whether any of `media` is watched rather than kept on a shelf.
pub(super) fn watched(media: &[String]) -> bool {
    media
        .iter()
        .any(|medium| !SHELF_MEDIA.contains(&medium.as_str()))
}

/// The service among `installed` that `id` answers for: the upstream it fronts, where it is
/// an adapter, and otherwise itself.
pub(crate) fn behind<'a>(installed: &'a [Installed], id: &str) -> Option<&'a Placed> {
    installed.iter().find_map(|one| {
        let placed = one.services.iter().find(|placed| placed.service == id)?;
        Some(one.upstream_of(placed).unwrap_or(placed))
    })
}

/// Whether the service `id`, or the upstream it fronts, is published to the household.
fn published(manifest: &Manifest, installed: &[Installed], id: &str) -> bool {
    behind(installed, id).map_or_else(
        || {
            manifest
                .services
                .iter()
                .any(|service| service.id == id && service.bind == Some(Bind::Lan))
        },
        |placed| {
            matches!(
                placed.reached,
                Some(Reached::Household { .. } | Reached::Proxied { .. })
            )
        },
    )
}

/// Every media server of the stack and of `installed`.
fn servers<'a>(manifest: &'a Manifest, installed: &'a [Installed]) -> Vec<Server<'a>> {
    claimants(manifest, installed, (serve::CAPABILITY, &[]), TRUSTED)
        .into_iter()
        .map(|one| {
            let media = files(manifest, installed, &one.service);
            Server {
                media,
                watched: watched(media),
                by_itself: published(manifest, installed, &one.service),
            }
        })
        .collect()
}

/// Whether the household goes on being served `medium` with `chosen` filling `media.serve`:
/// by the chosen one, or by one that serves nothing watched, which no choice stops, and that
/// the household reaches by itself.
fn stays(servers: &[Server<'_>], chosen: &[String], medium: &str) -> bool {
    let among = |media: &[String]| media.iter().any(|one| one == medium);
    among(chosen)
        || servers
            .iter()
            .any(|one| !one.watched && one.by_itself && among(one.media))
}

/// Whether the choice of `chosen` for `media.serve` stands in for the media server `other`: one
/// that serves something watched, each of whose media goes on being served.
pub(super) fn stood_in(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &str,
    other: &str,
) -> bool {
    let servers = servers(manifest, installed);
    let theirs = files(manifest, installed, chosen);
    let own = files(manifest, installed, other);
    watched(own) && own.iter().all(|medium| stays(&servers, theirs, medium))
}

/// What choosing `chosen` for `media.serve` over `filler`, which fills it now, would leave with
/// nothing to serve it to the household; what is watched where `chosen` serves none of that,
/// since the guard and what plays from the stack follow the choice.
pub(super) fn unserved(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &str,
    filler: &str,
) -> Vec<String> {
    let servers = servers(manifest, installed);
    let theirs = files(manifest, installed, chosen);
    let own = files(manifest, installed, filler);
    let shelved = !watched(theirs);
    own.iter()
        .filter(|medium| {
            !stays(&servers, theirs, medium) || (shelved && !SHELF_MEDIA.contains(&medium.as_str()))
        })
        .cloned()
        .collect()
}
