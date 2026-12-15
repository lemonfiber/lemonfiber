//! Registering each indexer source with the indexer search, so the curators search the
//! Torznab API it serves as they search every other indexer.
//!
//! Each filler of `indexer.source` is asked its Torznab API, and handed to the filler of
//! `indexer.search` through `add_indexer` under a name and a tag the core owns, never the
//! name the source gives itself, so a source cannot take over an indexer the search holds.
//! Only an API at the source service's own host and port on the stack's network is handed
//! on, so a source cannot point the indexer search, and the key, at another service.
//! An indexer search declaring no minor that answers `add_indexer`, answering it
//! unsupported, or holding an indexer by that name it says the core did not add, leaves the
//! source unregistered and says so; a source that does not answer leaves what the indexer
//! search holds as it is.

use lemonfiber_contract::capabilities::indexer::{search, source, SOURCE_TAG};

use super::Ctx;
use crate::app::needing::Needed;
use crate::app::targets::{spoken, Spoken};
use crate::ports::service::{
    AddsIndexers as _, Failure, IndexerAdded, Sourcing as _, TorznabApi, TorznabIndexer,
};
use crate::seed::{State, Wiring};
use crate::wiring::{Address, Filler, Fillers};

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
        let serving = fillers.fronted_by(speaking).unwrap_or(speaking);
        wirings.push(Wiring::settled(
            format!("{} into {}", serving.name, indexer.name),
            registered(ctx, fillers, (serving, speaking), indexer).await,
        ));
    }
    wirings
}

/// What handing the source `serving`, asked through `speaking`, to `indexer` came to.
async fn registered(
    ctx: &Ctx,
    fillers: &Fillers,
    (serving, speaking): (&Filler, &Filler),
    indexer: &Filler,
) -> State {
    let named = &serving.name;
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
    let api = match source::Adapter(asked).torznab().await {
        Ok(api) => api,
        Err(failure) => return crate::seed::unreached(&failure),
    };
    if let Err(reason) = at_its_own_address(named, serving.address.as_ref(), &api) {
        return State::Unmatched { reason };
    }
    let Spoken::Over(adding) = spoken(ctx, searching, search::CAPABILITY, search::MAJOR).await
    else {
        return unasked(&indexer.name, search::CAPABILITY);
    };
    let given = TorznabIndexer {
        dry_run: ctx.dry_run,
        name: format!("lemonfiber: {named}"),
        url: api.url,
        api_key: api.api_key,
        categories: api.categories,
        tag: SOURCE_TAG.to_owned(),
    };
    match search::Adapter(adding).add_indexer(&given).await {
        Ok(IndexerAdded::Unchanged) => State::AlreadyWired,
        Ok(IndexerAdded::Added | IndexerAdded::Changed) if ctx.dry_run => State::WouldWire {
            yours: None,
            ours: Some(given.url),
        },
        Ok(IndexerAdded::Added | IndexerAdded::Changed) => State::Wired,
        Ok(IndexerAdded::Untagged) => State::Unmatched {
            reason: format!(
                "{} holds an indexer named {:?} that lemonfiber did not add, left as it is, so \
                 {named} is not registered with it",
                indexer.name, given.name
            ),
        },
        Err(Failure::Unsupported { detail, .. }) => State::Unmatched {
            reason: format!(
                "{} cannot register {named}, so it is not registered: {detail}",
                indexer.name
            ),
        },
        Err(failure) => crate::seed::unreached(&failure),
    }
}

/// Whether `api` is served at `address`, the host and port the source `named` answers at on
/// the stack's network, or why it is not, naming only the host and port it answered.
fn at_its_own_address(
    named: &str,
    address: Option<&Address>,
    api: &TorznabApi,
) -> Result<(), String> {
    let Some(address) = address else {
        return Err(format!(
            "{named} declares no port it listens on, so its Torznab API is not registered"
        ));
    };
    let answered = url::Url::parse(&api.url).ok().filter(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.username().is_empty()
            && url.password().is_none()
    });
    let at = answered
        .as_ref()
        .and_then(|url| Some((url.host_str()?, url.port_or_known_default()?)));
    match at {
        Some((host, port)) if host == address.host && port == address.port => Ok(()),
        Some((host, port)) => Err(format!(
            "{named} answered a Torznab API at {host}:{port}, not at its own {}:{}, so it is \
             not registered",
            address.host, address.port
        )),
        None => Err(format!(
            "{named} answered a Torznab API at no host and port it can be reached on, so it is \
             not registered"
        )),
    }
}

/// `named`, which cannot be asked over `capability`, leaving what is held as it is.
fn unasked(named: &str, capability: &str) -> State {
    State::Skipped {
        reason: format!("{named} cannot be asked over {capability}, so nothing is registered"),
    }
}
