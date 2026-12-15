//! Registering each indexer source with the indexer search, so the curators search the
//! Torznab API it serves as they search every other indexer.
//!
//! Each filler of `indexer.source` is asked its name and its Torznab API, and handed to
//! the filler of `indexer.search` through `add_indexer`, named as the source names itself.
//! An indexer search declaring no minor that answers `add_indexer`, or answering it
//! unsupported, leaves the source unregistered and says so; a source that does not answer
//! leaves what the indexer search holds as it is.

use lemonfiber_contract::capabilities::indexer::{search, source};

use super::Ctx;
use crate::app::needing::Needed;
use crate::app::targets::{spoken, Spoken};
use crate::ports::service::{
    AddsIndexers as _, Failure, IndexerAdded, Sourcing as _, TorznabIndexer,
};
use crate::seed::{State, Wiring};
use crate::wiring::{Filler, Fillers};

/// Registering a source, which the indexer search's contract gained after its first minor.
const ADDING: Needed = Needed {
    capability: search::CAPABILITY,
    major: search::MAJOR,
    operation: "add_indexer",
};

/// Hand every indexer source to the indexer search, each reported on its own.
pub(super) async fn seed_sources(ctx: &Ctx, fillers: &Fillers) -> Vec<Wiring> {
    let Some((indexer, _)) = fillers.filling(search::CAPABILITY) else {
        return Vec::new();
    };
    let mut wirings = Vec::new();
    for speaking in fillers
        .services()
        .filter(|one| one.contracted(source::CAPABILITY, source::MAJOR))
    {
        let named = &fillers.fronted_by(speaking).unwrap_or(speaking).name;
        wirings.push(Wiring::settled(
            format!("{named} into {}", indexer.name),
            registered(ctx, fillers, (named, speaking), indexer).await,
        ));
    }
    wirings
}

/// What handing the source `named`, asked through `speaking`, to `indexer` came to.
async fn registered(
    ctx: &Ctx,
    fillers: &Fillers,
    (named, speaking): (&str, &Filler),
    indexer: &Filler,
) -> State {
    let searching = fillers.fronting(indexer).unwrap_or(indexer);
    if !ADDING.reached_at(searching.declares(ADDING.capability, ADDING.major)) {
        return State::Unmatched {
            reason: format!(
                "{} does not declare {}, so {named} is not registered with it",
                indexer.name,
                ADDING.named()
            ),
        };
    }
    let Spoken::Over(asked) = spoken(ctx, speaking, source::CAPABILITY, source::MAJOR).await else {
        return unasked(named, source::CAPABILITY);
    };
    let asked = source::Adapter(asked);
    let (identity, api) = match (asked.identity().await, asked.torznab().await) {
        (Ok(identity), Ok(api)) => (identity, api),
        (Err(failure), _) | (_, Err(failure)) => return crate::seed::unreached(&failure),
    };
    let Spoken::Over(adding) = spoken(ctx, searching, search::CAPABILITY, search::MAJOR).await
    else {
        return unasked(&indexer.name, search::CAPABILITY);
    };
    let given = TorznabIndexer {
        dry_run: ctx.dry_run,
        name: identity.name,
        url: api.url,
        api_key: api.api_key,
        categories: api.categories,
    };
    match search::Adapter(adding).add_indexer(&given).await {
        Ok(IndexerAdded::Unchanged) => State::AlreadyWired,
        Ok(IndexerAdded::Added | IndexerAdded::Changed) if ctx.dry_run => State::WouldWire {
            yours: None,
            ours: Some(given.url),
        },
        Ok(IndexerAdded::Added | IndexerAdded::Changed) => State::Wired,
        Err(Failure::Unsupported { detail, .. }) => State::Unmatched {
            reason: format!(
                "{} cannot register {named}, so it is not registered: {detail}",
                indexer.name
            ),
        },
        Err(failure) => crate::seed::unreached(&failure),
    }
}

/// `named`, which cannot be asked over `capability`, leaving what is held as it is.
fn unasked(named: &str, capability: &str) -> State {
    State::Skipped {
        reason: format!("{named} cannot be asked over {capability}, so nothing is registered"),
    }
}
