//! Registering each indexer source with the indexer search, so the curators search the
//! Torznab API it serves as they search every other indexer.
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
//! The core keeps, per source per indexer search, a fingerprint of the key it last handed
//! on, keyed under the secret store's own key, and never the key itself nor reads back
//! the one the indexer search holds. Where it keeps none, or the source's key no longer
//! matches it, an indexer search declaring the minor that takes `rekey` is asked to
//! write the key over its own; one declaring an earlier minor is said to perhaps still
//! hold the earlier key. A rehearsal keeps no fingerprint.

use lemonfiber_contract::capabilities::indexer::{search, source, SOURCE_TAG};

use super::Ctx;
use crate::app::needing::Needed;
use crate::app::targets::{spoken, Spoken};
use crate::baseline::Baseline;
use crate::ports::service::{
    AddsIndexers as _, Failure, IndexerAdded, Sourcing as _, TorznabApi, TorznabIndexer,
    REKEYED_FROM,
};
use crate::seed::{State, Wiring};
use crate::wiring::{Address, Filler, Fillers};

/// Registering a source, which the indexer search's contract gained after its first minor.
const ADDING: Needed = Needed {
    capability: search::CAPABILITY,
    major: search::MAJOR,
    operation: "add_indexer",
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
    let sources: Vec<Source<'_>> = fillers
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
        .collect();
    let mut wirings = Vec::new();
    for (at, one) in sources.iter().enumerate() {
        let alike: Vec<&str> = sources
            .iter()
            .enumerate()
            .filter(|(other, them)| {
                *other != at && them.registered_as.eq_ignore_ascii_case(&one.registered_as)
            })
            .map(|(_, them)| them.serving.id.as_str())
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
    wirings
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
    let searching = fillers.fronting(indexer).unwrap_or(indexer);
    let declared = searching.declares(ADDING.capability, ADDING.major);
    if !ADDING.reached_at(declared) {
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
    let keyed = Keyed::of(
        ctx,
        baseline.expected(&indexer.id, &field(registered_as)),
        &api,
    );
    let rekeys = declared.is_some_and(|minor| minor >= REKEYED_FROM);
    let given = TorznabIndexer {
        dry_run: ctx.dry_run,
        name: registered_as.clone(),
        url: api.url,
        api_key: api.api_key,
        categories: api.categories,
        tag: SOURCE_TAG.to_owned(),
        rekey: rekeys && keyed.moved(),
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
                    ours: Some(given.url),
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

/// The field the fingerprint of the key of the source registered as `registered_as` is
/// kept under.
fn field(registered_as: &str) -> String {
    format!("{SOURCE_KEY}{registered_as}")
}

/// The fingerprint kept for a source's key, and the one the key it answers now has.
struct Keyed {
    kept: Option<String>,
    now: Option<String>,
}

impl Keyed {
    /// `kept` beside the fingerprint of the key `api` answers, keyed under the secret
    /// store's own key, made where the store holds none yet and this run is not a
    /// rehearsal, or none where there is no store.
    fn of(ctx: &Ctx, kept: Option<&str>, api: &TorznabApi) -> Self {
        let now = if ctx.dry_run {
            crate::settings::Stores::of(ctx).secrets.keyed(&api.api_key)
        } else {
            crate::settings::secrets_at(ctx)
                .and_then(|at| crate::settings::keyed_at(&at, ctx.seams.random.as_ref()).ok())
                .and_then(|secrets| secrets.keyed(&api.api_key))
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
