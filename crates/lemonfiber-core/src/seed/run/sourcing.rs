//! Registering each indexer source with the indexer search, so the curators search the
//! Torznab API it serves as they search every other indexer, the operator's own indexer
//! beside them, and taking back out each one the core registered and no longer offers.
//!
//! Each filler of `indexer.source` is asked its Torznab API, and handed to the filler of
//! `indexer.search` through `add_indexer` under a tag the core owns and a name built from
//! the bringing plugin's id and the service's id, never a name the source or its plugin
//! chooses, so a source cannot take over an indexer the search holds; two sources resolving
//! to one name are neither registered, so no source's pass changes another's indexer.
//! Only an API at the source service's own host and port on the stack's network is handed
//! on, so a source cannot point the indexer search, and the key, at another service.
//! An indexer search declaring no minor that answers `add_indexer`, answering it
//! unsupported, or holding an indexer by that name it says the core did not add, leaves the
//! source unregistered and says so; a source that does not answer leaves what the indexer
//! search holds as it is.
//!
//! The core keeps, per indexer it registered per indexer search, a fingerprint of the key
//! it last handed on, keyed under the secret store's own key, and never the key itself nor
//! reads back the one the indexer search holds. Where it keeps none, or the key no longer
//! matches it, an indexer search declaring the minor that takes `rekey` is asked to write
//! the key over its own; one declaring an earlier minor is said to perhaps still hold the
//! earlier key. A rehearsal keeps no fingerprint. The fingerprints are also how the core
//! knows which indexers it registered, so it asks to take back out only those. A source the
//! operator declared unmanaged is not asked and stays registered as it is.

use lemonfiber_contract::capabilities::indexer::{search, source, SOURCE_TAG};

use super::Ctx;
use crate::app::targets::{spoken, Spoken};
use crate::baseline::Baseline;
use crate::ports::service::{
    AddsIndexers as _, Failure, IndexerAdded, IndexerProtocol, Sourcing as _, TorznabApi,
    TorznabIndexer, PROTOCOL_AND_REMOVAL_FROM, REKEYED_FROM,
};
use crate::seed::{State, Wiring};
use crate::wiring::{Address, Filler, Fillers};

mod caps;
pub(crate) mod operators;
mod removing;

/// Registering a source, which the indexer search's contract gained after its first minor.
const ADDING: lemonfiber_contract::Named = search::add_indexer::OPERATION;

/// The protocol an indexer is reached over.
const PROTOCOL: crate::wiring::Field = crate::wiring::Field {
    capability: search::CAPABILITY,
    major: search::MAJOR,
    since: PROTOCOL_AND_REMOVAL_FROM,
};

/// That an indexer takes a changed key.
const REKEYED: crate::wiring::Field = crate::wiring::Field {
    capability: search::CAPABILITY,
    major: search::MAJOR,
    since: REKEYED_FROM,
};

/// The field a source's key fingerprint is kept under in the indexer search's baseline,
/// before the name the core registers the source as.
const SOURCE_KEY: &str = "source key: ";

/// One indexer source: the service serving its API, the filler it is asked through, and
/// the name the core registers it under.
struct Source<'a> {
    serving: &'a Filler,
    speaking: &'a Filler,
    registered_as: String,
}

/// Hand every indexer source to the indexer search, each reported on its own.
pub(super) async fn seed_sources(
    ctx: &Ctx,
    fillers: &Fillers,
    baseline: &mut Baseline,
) -> Vec<Wiring> {
    let Some((indexer, _)) = fillers.filling(search::CAPABILITY) else {
        return Vec::new();
    };
    let operators = operators::configured(ctx);
    let sources = sources(fillers);
    let claims: Vec<(&str, &str)> = sources
        .iter()
        .map(|one| (one.registered_as.as_str(), one.serving.id.as_str()))
        .chain(operators.named().map(|name| (name, operators::YOURS)))
        .collect();
    let mut wirings = Vec::new();
    for (at, one) in sources.iter().enumerate() {
        let alike: Vec<&str> = claims
            .iter()
            .enumerate()
            .filter(|(other, (name, _))| {
                *other != at && name.eq_ignore_ascii_case(&one.registered_as)
            })
            .map(|(_, (_, claimed_by))| *claimed_by)
            .collect();
        let state = if alike.is_empty() {
            registered(ctx, fillers, one, (indexer, &mut *baseline)).await
        } else {
            State::Unmatched {
                reason: format!(
                    "{} and {} would both be registered with {} as {:?}, so neither is",
                    one.serving.id,
                    alike.join(" and "),
                    indexer.name,
                    one.registered_as
                ),
            }
        };
        wirings.push(Wiring::settled(
            format!("{} into {}", one.serving.name, indexer.name),
            state,
        ));
    }
    let names: Vec<&str> = sources
        .iter()
        .map(|one| one.registered_as.as_str())
        .collect();
    wirings.extend(
        operators::seeded(ctx, fillers, (indexer, &mut *baseline), &operators, &names).await,
    );
    let left_alone = left_alone(fillers);
    let offered: Vec<&str> = claims
        .iter()
        .map(|(name, _)| *name)
        .chain(left_alone.iter().map(String::as_str))
        .collect();
    wirings.extend(removing::taken_back(ctx, fillers, (indexer, baseline), &offered).await);
    wirings
}

/// Every indexer source among `fillers`, whether or not it answers.
fn sources(fillers: &Fillers) -> Vec<Source<'_>> {
    fillers
        .services()
        .filter(|one| one.contracted(source::CAPABILITY, source::MAJOR))
        .map(|speaking| {
            let serving = fillers.fronted_by(speaking).unwrap_or(speaking);
            Source {
                serving,
                speaking,
                registered_as: registered_as(serving),
            }
        })
        .collect()
}

/// The name the core registers each indexer source among `fillers` that is left to the
/// operator under.
fn left_alone(fillers: &Fillers) -> Vec<String> {
    fillers
        .unmanaged()
        .filter(|one| one.contracted(source::CAPABILITY, source::MAJOR))
        .map(|speaking| registered_as(fillers.behind(speaking)))
        .collect()
}

/// The name the core registers each indexer source among `fillers` under.
fn registered_names(fillers: &Fillers) -> Vec<String> {
    sources(fillers)
        .into_iter()
        .map(|one| one.registered_as)
        .collect()
}

/// The name the core registers the source `serving` under: the bringing plugin's id and
/// the service's id, or the service's id alone for a service the stack ships.
pub(super) fn registered_as(serving: &Filler) -> String {
    match serving.brought_by() {
        Some(plugin) => format!("lemonfiber: {plugin}/{}", serving.id),
        None => format!("lemonfiber: {}", serving.id),
    }
}

/// What handing the source `one` to `indexer` came to.
async fn registered(
    ctx: &Ctx,
    fillers: &Fillers,
    one: &Source<'_>,
    (indexer, baseline): (&Filler, &mut Baseline),
) -> State {
    let Source {
        serving,
        speaking,
        registered_as,
    } = one;
    let named = &serving.name;
    let searching = match adding(fillers, indexer, named) {
        Ok(searching) => searching,
        Err(state) => return state,
    };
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
    let handing = Handing {
        named,
        registered_as,
        api,
        protocol: IndexerProtocol::Torrent,
    };
    handed(ctx, &handing, (indexer, searching, baseline)).await
}

/// One indexer handed to the indexer search: the name it is said by, the name the core
/// registers it under, the API it is reached at with its key, and its protocol.
struct Handing<'a> {
    named: &'a str,
    registered_as: &'a str,
    api: TorznabApi,
    protocol: IndexerProtocol,
}

/// The service asked for `indexer`, where it offers `add_indexer`, or what handing it `named`
/// comes to where it does not.
fn adding<'f>(fillers: &'f Fillers, indexer: &'f Filler, named: &str) -> Result<&'f Filler, State> {
    let searching = fillers.fronting(indexer).unwrap_or(indexer);
    if searching.offers(&ADDING) {
        Ok(searching)
    } else {
        Err(State::Unmatched {
            reason: format!(
                "{}, so {named} is not registered with it",
                searching.unoffered(&ADDING)
            ),
        })
    }
}

/// What handing `handing` to `indexer`, asked through `searching`, came to.
async fn handed(
    ctx: &Ctx,
    handing: &Handing<'_>,
    (indexer, searching, baseline): (&Filler, &Filler, &mut Baseline),
) -> State {
    let Handing {
        named,
        registered_as,
        api,
        protocol,
    } = handing;
    if *protocol == IndexerProtocol::Usenet && !searching.takes(&PROTOCOL) {
        return State::Unmatched {
            reason: format!(
                "{} declares no minor that holds a Usenet indexer, so {named} is not handed to \
                 it; update the {} plugin, then run lemonfiber seed",
                indexer.name, indexer.name
            ),
        };
    }
    let Spoken::Over(adding) = spoken(ctx, searching, search::CAPABILITY, search::MAJOR).await
    else {
        return unasked(&indexer.name, search::CAPABILITY);
    };
    let keyed = Keyed::of(
        ctx,
        baseline.expected(&indexer.id, &field(registered_as)),
        &api.api_key,
    );
    let rekeys = searching.takes(&REKEYED);
    let given = TorznabIndexer {
        dry_run: ctx.dry_run,
        name: (*registered_as).to_owned(),
        url: api.url.clone(),
        api_key: api.api_key.clone(),
        categories: api.categories.clone(),
        tag: SOURCE_TAG.to_owned(),
        rekey: rekeys && keyed.moved(),
        protocol: *protocol,
    };
    let added = search::Adapter(adding).add_indexer(&given).await;
    let taken = matches!(
        added,
        Ok(IndexerAdded::Added | IndexerAdded::Changed | IndexerAdded::Unchanged)
    );
    if let (true, false, Some(now)) = (taken, ctx.dry_run, &keyed.now) {
        baseline.record(&indexer.id, &field(registered_as), now, ctx.stamp());
    }
    if taken && keyed.earlier() && !rekeys {
        return State::Unmatched {
            reason: format!(
                "{} declares no minor that takes a changed key, so it may still hold {named}'s \
                 earlier key",
                indexer.name
            ),
        };
    }
    match added {
        Ok(IndexerAdded::Unchanged) => State::AlreadyWired,
        Ok(IndexerAdded::Added | IndexerAdded::Changed) => {
            if ctx.dry_run {
                State::WouldWire {
                    yours: None,
                    ours: Some(crate::error::withheld::without_credentials(&given.url)),
                }
            } else {
                State::Wired
            }
        }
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
pub(super) fn at_its_own_address(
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
        .and_then(|url| url.host_str().zip(url.port_or_known_default()));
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

/// The field the fingerprint of the key of the indexer registered as `registered_as` is
/// kept under.
fn field(registered_as: &str) -> String {
    format!("{SOURCE_KEY}{registered_as}")
}

/// The fingerprint kept for an indexer's key, and the one the key it is handed with now
/// has.
struct Keyed {
    kept: Option<String>,
    now: Option<String>,
}

impl Keyed {
    /// `kept` beside the fingerprint of `key`, keyed under the secret store's own key,
    /// made where the store holds none yet and this run is not a rehearsal, or none where
    /// there is no store.
    fn of(ctx: &Ctx, kept: Option<&str>, key: &str) -> Self {
        let now = if ctx.dry_run {
            crate::settings::Stores::of(ctx).secrets.keyed(key)
        } else {
            crate::settings::secrets_at(ctx)
                .and_then(|at| crate::settings::keyed_at(&at, ctx.seams.random.as_ref()).ok())
                .and_then(|secrets| secrets.keyed(key))
        };
        Self {
            kept: kept.map(ToOwned::to_owned),
            now,
        }
    }

    /// Whether no fingerprint is kept, or the key no longer matches it.
    fn moved(&self) -> bool {
        self.kept.is_none() || self.kept != self.now
    }

    /// Whether a fingerprint is kept that the key no longer matches.
    fn earlier(&self) -> bool {
        self.kept.is_some() && self.kept != self.now
    }
}

/// `named`, which cannot be asked over `capability`, leaving what is held as it is.
fn unasked(named: &str, capability: &str) -> State {
    State::Skipped {
        reason: format!("{named} cannot be asked over {capability}, so nothing is registered"),
    }
}
