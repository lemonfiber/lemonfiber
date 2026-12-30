//! The curators a choice of one stands in for: each other curator filing only media the
//! chosen one files, and the one that files some of them and others besides.

use lemonfiber_contract::capabilities::library::curate;
use lemonfiber_manifest::Manifest;

use crate::plugin::first_party::FirstParty;
use crate::plugin::Installed;

/// A curator the choice of another cannot stand in for: it files media the chosen one files,
/// and media the chosen one does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Straddling {
    /// The curator.
    pub(super) service: String,
    /// The media types both file.
    pub(super) both: Vec<String>,
    /// The media types only it files.
    pub(super) only: Vec<String>,
}

/// The media `service` files: its own, or where it is an adapter, those of the upstream it
/// fronts; none where it is no service here.
pub(super) fn files<'a>(
    manifest: &'a Manifest,
    installed: &'a [Installed],
    service: &str,
) -> &'a [String] {
    installed
        .iter()
        .find_map(|one| {
            one.services
                .iter()
                .find(|placed| placed.service == service)
                .map(|placed| {
                    one.upstream_of(placed)
                        .unwrap_or(placed)
                        .media_types
                        .as_slice()
                })
        })
        .or_else(|| {
            manifest
                .services
                .iter()
                .find(|one| one.id == service)
                .map(|one| one.media_types.as_slice())
        })
        .unwrap_or_default()
}

/// Each of `names`, the claimants of `capability`, that the curator `chose` names stands in
/// for: every other one each of whose media types it files. Nothing for any capability but
/// `library.curate`, where nothing is chosen, or where `chose` is none of `names`.
pub(super) fn passed_over(
    manifest: &Manifest,
    (installed, trusted): (&[Installed], &[FirstParty]),
    capability: &str,
    chose: Option<&str>,
    names: &[String],
) -> Vec<String> {
    let Some(chosen) = chose
        .filter(|_| capability == curate::CAPABILITY)
        .and_then(|chose| super::choosing::answering(installed, trusted, names, chose))
    else {
        return Vec::new();
    };
    let theirs = files(manifest, installed, &chosen);
    names
        .iter()
        .filter(|one| **one != chosen)
        .filter(|one| {
            let own = files(manifest, installed, one);
            !own.is_empty() && own.iter().all(|medium| theirs.contains(medium))
        })
        .cloned()
        .collect()
}

/// The first of `names`, the claimants of `capability`, filing both a media type `chosen`
/// files and one it does not. Nothing for any capability but `library.curate`.
pub(super) fn straddling(
    manifest: &Manifest,
    installed: &[Installed],
    capability: &str,
    chosen: &str,
    names: &[String],
) -> Option<Straddling> {
    if capability != curate::CAPABILITY {
        return None;
    }
    let theirs = files(manifest, installed, chosen);
    names
        .iter()
        .filter(|one| one.as_str() != chosen)
        .find_map(|one| {
            let (both, only): (Vec<String>, Vec<String>) = files(manifest, installed, one)
                .iter()
                .cloned()
                .partition(|medium| theirs.contains(medium));
            (!both.is_empty() && !only.is_empty()).then(|| Straddling {
                service: one.clone(),
                both,
                only,
            })
        })
}
