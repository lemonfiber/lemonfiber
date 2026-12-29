//! The operator's own indexer, `INDEXER_URL` and `INDEXER_APIKEY`, handed to the indexer
//! search the way the sources are.
//!
//! It is registered as `lemonfiber: <host>` under the core's tag, as the protocol it
//! serves, with the categories its own `t=caps` answers. Its protocol is the one the stack
//! downloads over, or `INDEXER_PROTOCOL` where it downloads over both; where that names
//! neither, nothing is handed and the pass says what to set. The key is the operator's,
//! so it is handed only to an indexer search that is the stack's own, a first-party
//! plugin's, or a third-party plugin's whose plugin holds the operator's grant of it. A
//! `config set` of any of the three hands it on at once and says whether the indexer
//! search took it.

use lemonfiber_contract::capabilities::indexer::search;

use super::{adding, handed, Ctx, Handing};
use crate::baseline::Baseline;
use crate::config::{store, INDEXER_PROTOCOL_KEY, INDEXER_URL_KEY};
use crate::credential::Propagation;
use crate::ports::service::{IndexerProtocol, TorznabApi};
use crate::seed::{State, Wiring};
use crate::unmanaged::UNWRITTEN;
use crate::wiring::{Filler, Fillers, Withheld, INDEXER_KEY};

/// What the operator's indexer is said to be where its name is another's too.
pub(super) const YOURS: &str = "your own indexer";

/// The operator's indexer as the settings hold it.
pub(crate) struct Configured(Option<Result<Given, String>>);

/// The operator's indexer, given whole: its host, the name the core registers it under,
/// its address as given and as read, its key, and its protocol where the settings settle
/// one.
pub(crate) struct Given {
    host: String,
    registered_as: String,
    url: String,
    address: url::Url,
    key: String,
    protocol: Option<IndexerProtocol>,
}

impl Configured {
    /// The name the core registers it under, where it can be named.
    pub(super) fn named(&self) -> impl Iterator<Item = &str> {
        self.0
            .iter()
            .flatten()
            .map(|given| given.registered_as.as_str())
    }
}

/// The operator's indexer, where the stack downloads over a protocol and both halves of
/// it are recorded.
pub(crate) fn configured(ctx: &Ctx) -> Configured {
    let Some(file) = ctx
        .settings
        .env_file
        .as_deref()
        .and_then(|path| store::read(path).ok())
    else {
        return Configured(None);
    };
    let file = crate::settings::legacy::overlaid(ctx, file);
    let Some(indexer) = crate::config::indexer_from_env(&file) else {
        return Configured(None);
    };
    if !crate::config::Protocols::from_env(&file).any() {
        return Configured(None);
    }
    let read = url::Url::parse(&indexer.url)
        .ok()
        .and_then(|address| Some((address.host_str()?.to_ascii_lowercase(), address)));
    Configured(Some(read.ok_or_else(|| {
        format!("{INDEXER_URL_KEY} names no host, so your indexer is not handed to the indexer search")
    }).map(|(host, address)| Given {
        registered_as: format!("lemonfiber: {host}"),
        host,
        url: indexer.url,
        address,
        key: indexer.key,
        protocol: crate::config::indexer_protocol_from_env(&file),
    })))
}

/// What handing the operator's indexer to `indexer` came to, beside the sources the core
/// registers as `registered`: nothing where the settings hold no indexer.
pub(in crate::seed::run) async fn seeded(
    ctx: &Ctx,
    fillers: &Fillers,
    (indexer, baseline): (&Filler, &mut Baseline),
    configured: &Configured,
    registered: &[&str],
) -> Option<Wiring> {
    let given = match configured.0.as_ref()? {
        Ok(given) => given,
        Err(reason) => {
            return Some(Wiring::settled(
                format!("your indexer into {}", indexer.name),
                State::Unmatched {
                    reason: reason.clone(),
                },
            ))
        }
    };
    Some(handed_on(ctx, fillers, (indexer, baseline), given, registered).await)
}

/// What handing `given` to `indexer` came to.
async fn handed_on(
    ctx: &Ctx,
    fillers: &Fillers,
    (indexer, baseline): (&Filler, &mut Baseline),
    given: &Given,
    registered: &[&str],
) -> Wiring {
    let connection = format!("your indexer {} into {}", given.host, indexer.name);
    let named = format!("your indexer {}", given.host);
    if registered
        .iter()
        .any(|one| one.eq_ignore_ascii_case(&given.registered_as))
    {
        return Wiring::settled(
            connection,
            State::Unmatched {
                reason: format!(
                    "{YOURS} and a source would both be registered with {} as {:?}, so neither \
                     is",
                    indexer.name, given.registered_as
                ),
            },
        );
    }
    let Some(protocol) = given.protocol else {
        let mut wiring = Wiring::settled(
            connection,
            State::Skipped {
                reason: format!(
                    "this stack downloads over Usenet and torrents, and {INDEXER_PROTOCOL_KEY} \
                     names neither, so {named} is not handed to {}",
                    indexer.name
                ),
            },
        );
        wiring.escalate(
            format!("{} does not search {named}", indexer.name),
            format!(
                "say which your indexer serves: lemonfiber config set {INDEXER_PROTOCOL_KEY} \
                 torrent, or lemonfiber config set {INDEXER_PROTOCOL_KEY} usenet"
            ),
        );
        return wiring;
    };
    let state = handed_as(ctx, fillers, (indexer, baseline), given, (&named, protocol)).await;
    Wiring::settled(connection, state)
}

/// What handing `given`, said as `named` and served over `protocol`, to `indexer` came to,
/// where the key may cross to it, it declares `add_indexer` and the indexer says what it
/// serves.
async fn handed_as(
    ctx: &Ctx,
    fillers: &Fillers,
    (indexer, baseline): (&Filler, &mut Baseline),
    given: &Given,
    (named, protocol): (&str, IndexerProtocol),
) -> State {
    if let Some(withheld) = withholds(fillers, indexer) {
        return State::NotGranted {
            credential: withheld.setting.to_owned(),
            cure: withheld.cure(),
        };
    }
    let declared = match adding(fillers, indexer, named) {
        Ok(declared) => declared,
        Err(state) => return state,
    };
    let categories = match super::caps::categories(ctx, &given.address, &given.key).await {
        Ok(categories) => categories,
        Err(state) => return state,
    };
    let handing = Handing {
        named,
        registered_as: &given.registered_as,
        api: TorznabApi {
            url: given.url.clone(),
            api_key: given.key.clone(),
            categories,
        },
        protocol,
    };
    handed(ctx, fillers, &handing, (indexer, declared, baseline)).await
}

/// Where the operator's key may not be handed to `indexer`, asked through the adapter
/// standing in front of it where one does: the plugin it is withheld from and the cure.
fn withholds(fillers: &Fillers, indexer: &Filler) -> Option<Withheld> {
    fillers.withholds(INDEXER_KEY, fillers.fronting(indexer).unwrap_or(indexer))
}

/// What the indexer search called `name` is said to be among what reads the operator's
/// indexer.
fn consumer(name: &str) -> String {
    format!("{name}, the indexer aggregator")
}

/// The operator's indexer handed to the indexer search at once, as a `config set` of its
/// address, key or protocol does, and the indexer search reported as it stands: nothing
/// where there is no indexer search or the settings hold no indexer.
pub(crate) async fn propagated(ctx: &Ctx, fillers: &Fillers) -> Vec<Propagation> {
    let Some(configured) = configured(ctx).0 else {
        return Vec::new();
    };
    let Some((indexer, _)) = fillers.filling(search::CAPABILITY) else {
        return INDEXER_KEY
            .left_alone(fillers)
            .map(|name| Propagation::failed(&consumer(name), UNWRITTEN))
            .collect();
    };
    let consumer = consumer(&indexer.name);
    let given = match configured {
        Err(reason) => return vec![Propagation::failed(&consumer, &reason)],
        Ok(given) => given,
    };
    if let Some(withheld) = withholds(fillers, indexer) {
        return vec![Propagation::failed(
            &consumer,
            &withheld.reason(&indexer.name),
        )];
    }
    let registered = super::registered_names(fillers);
    let registered: Vec<&str> = registered.iter().map(String::as_str).collect();
    let (mut baseline, lost) = crate::seed::run::load_baseline(ctx).starting();
    let wiring = handed_on(ctx, fillers, (indexer, &mut baseline), &given, &registered).await;
    if !lost {
        crate::seed::run::save_baseline(ctx, &baseline);
    }
    vec![match wiring.state {
        State::Wired | State::AlreadyWired => Propagation::updated(&consumer),
        State::Unmatched { reason } | State::Skipped { reason } | State::Refused { reason } => {
            Propagation::failed(&consumer, &reason)
        }
        State::Failed { detail } => Propagation::failed(&consumer, &detail),
        _ => Propagation::failed(
            &consumer,
            &format!("{} did not say it holds your indexer", indexer.name),
        ),
    }]
}
