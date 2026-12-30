//! The capabilities the core asks over their contracts for its own use.

use crate::capabilities::{
    archive::extract, books, indexer::source, invite::decline, music, quality, request::intake,
    status::watch, stream::guard, subtitles::fetch,
};

/// The capabilities the core asks for its own use. Nothing else the bundle carries asks one,
/// save one the core asks of each filler, [`ASKED_OF_EACH_BY_THE_CORE`], which a service may
/// ask in the filler's own API too. It holds the curators to their quality preset, points the
/// subtitle finder at them, unpacks what a download client finished, guards the household's
/// streams, opens the request service, hands an invitation's refusal to the service that
/// declines it, carries a member's ask for music or books to the curator that files it, holds
/// the outside watcher to the monitors the stack owes it, and hands every indexer source to
/// the indexer search.
pub const ASKED_BY_THE_CORE: [&str; 10] = [
    quality::sync::CAPABILITY,
    fetch::CAPABILITY,
    extract::CAPABILITY,
    guard::CAPABILITY,
    intake::CAPABILITY,
    decline::CAPABILITY,
    music::curate::CAPABILITY,
    books::curate::CAPABILITY,
    watch::CAPABILITY,
    source::CAPABILITY,
];

/// Those of them the core asks of every filler at once rather than of one: it hands each
/// indexer source to the indexer search.
pub const ASKED_OF_EACH_BY_THE_CORE: [&str; 1] = [source::CAPABILITY];

/// Whether the core asks one filler of `capability` for its own use.
#[must_use]
pub fn of_one(capability: &str) -> bool {
    ASKED_BY_THE_CORE.contains(&capability) && !ASKED_OF_EACH_BY_THE_CORE.contains(&capability)
}
