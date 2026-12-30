//! Handing each automation what it reaches: a cross-seed tool its torrent client and every
//! indexer's feed, and an announce watcher every download client and curator it delivers
//! to.
//!
//! What a tool is handed replaces what it holds, so each list goes whole or not at all: a
//! destination left out of one call is one it stops delivering to.

use lemonfiber_contract::capabilities::indexer::search;
use lemonfiber_contract::capabilities::release::announce;
use lemonfiber_contract::capabilities::torrent::crossseed;

use super::clients::{held, Held, Holder};
use super::connecting::{pairings, Cleared, Connection};
use super::restarting::Restarting;
use super::Ctx;
use crate::app::needing::{Needed, MAKING_FILTERS};
use crate::app::targets::{spoken, Spoken};
use crate::automations::Settling;
use crate::ports::service::{
    not_yet, AnnounceDestinations, AnnounceTarget, Announcing, Applied, Credential,
    CrossSeedClient, CrossSeedIndexers, CrossSeeding, Failure, Feeding, Handed, Protocol,
    TorznabFeed,
};
use crate::seed::{State, Wiring};
use crate::wiring::{Address, Filler, Fillers};

/// Every enabled indexer's feed, which a cross-seed tool is handed.
const FEEDS: Needed = Needed {
    capability: search::CAPABILITY,
    major: search::MAJOR,
    operation: "feeds",
};

/// One automation and everything it reaches.
struct Reaching<'a> {
    /// The automation.
    asker: Cleared<'a>,
    /// Each download client, where it is reached and the API it answers in.
    clients: Vec<(&'a Filler, &'a Address, Protocol)>,
    /// Each indexer whose feeds it searches.
    indexers: Vec<&'a Filler>,
    /// Each curator it delivers to, where it is reached, its API and the media it files.
    curators: Vec<(&'a Filler, &'a Address, Protocol, String)>,
}

/// Whether `asker` is an automation this pass hands what it reaches.
fn automates(asker: &Cleared<'_>) -> bool {
    let answering = asker.answering();
    answering.contracted(crossseed::CAPABILITY, crossseed::MAJOR)
        || answering.contracted(announce::CAPABILITY, announce::MAJOR)
}

/// Every automation and what it reaches.
fn reaching(fillers: &Fillers) -> Vec<Reaching<'_>> {
    let mut found: Vec<Reaching<'_>> = Vec::new();
    for pairing in pairings(fillers) {
        let Ok((made, at, asker)) = pairing.made else {
            continue;
        };
        if !automates(&asker) {
            continue;
        }
        if let Some(one) = found.iter_mut().find(|one| one.asker.id == asker.id) {
            one.reached(pairing.filler, at, made);
        } else {
            let mut one = Reaching {
                asker,
                clients: Vec::new(),
                indexers: Vec::new(),
                curators: Vec::new(),
            };
            one.reached(pairing.filler, at, made);
            found.push(one);
        }
    }
    found
}

impl<'a> Reaching<'a> {
    /// `filler`, reached at `at`, kept as what `made` connects it as: a download client,
    /// an indexer, or a curator; nothing where it is none of them.
    fn reached(&mut self, filler: &'a Filler, at: &'a Address, made: Connection) {
        match made {
            Connection::DownloadClient(protocol) => self.clients.push((filler, at, protocol)),
            Connection::Feeds => self.indexers.push(filler),
            Connection::Destination { protocol, media } => {
                self.curators.push((filler, at, protocol, media));
            }
            _ => {}
        }
    }
}

/// Hand every automation what it reaches: the cross-seed tool its torrent client and its
/// indexers' feeds, the announce watcher every destination.
pub(super) async fn seed_automations(ctx: &Ctx, fillers: &Fillers) -> Vec<Wiring> {
    let held = held(ctx, fillers);
    let mut wirings = Vec::new();
    for one in reaching(fillers) {
        let answering = one.asker.answering();
        let crossing = (crossseed::CAPABILITY, crossseed::MAJOR);
        if let Some(tool) = asked(ctx, fillers, answering, crossing).await {
            wirings.extend(client(ctx, &tool, &one, &held).await);
            if let Some(fed) = indexers(ctx, fillers, &tool, &one).await {
                wirings.extend(fed.reported(&one.asker.name));
            }
        }
        let announcing = (announce::CAPABILITY, announce::MAJOR);
        if let Some(watcher) = asked(ctx, fillers, answering, announcing).await {
            wirings.extend(destinations(ctx, &watcher, &one, &held).await);
            wirings.extend(filters(ctx, &watcher, &one.asker).await);
        }
    }
    wirings
}

/// Every indexer's feed handed to each cross-seed tool again, after what is left out of them
/// changed: what each hand-over came to.
pub(super) async fn hand_indexers(ctx: &Ctx, fillers: &Fillers) -> Vec<Fed> {
    let mut handed = Vec::new();
    for one in reaching(fillers) {
        let answering = one.asker.answering();
        let crossing = (crossseed::CAPABILITY, crossseed::MAJOR);
        if !answering.contracted(crossing.0, crossing.1) || one.indexers.is_empty() {
            continue;
        }
        handed.extend(match asked(ctx, fillers, answering, crossing).await {
            Some(tool) => indexers(ctx, fillers, &tool, &one).await,
            None => Some(Fed::kept_back(
                searching(&one),
                State::Skipped {
                    reason: format!(
                        "{} could not be asked, so it still searches what it was handed before",
                        one.asker.name
                    ),
                },
            )),
        });
    }
    handed
}

/// What handing the tool of `one` every indexer's feed is called.
fn searching(one: &Reaching<'_>) -> String {
    format!("{} searching every indexer", one.asker.name)
}

/// What handing a cross-seed tool every indexer's feed came to.
pub(super) struct Fed {
    /// The hand-over.
    pub(super) wiring: Wiring,
    /// Each name the operator leaves out that no indexer carries.
    pub(super) unknown: Vec<String>,
}

impl Fed {
    /// Nothing handed over at `connection`, resting in `state`.
    fn kept_back(connection: String, state: State) -> Self {
        Self {
            wiring: Wiring::settled(connection, state),
            unknown: Vec::new(),
        }
    }

    /// The hand-over to `asker`, and each name left out that no indexer carries.
    fn reported(self, asker: &str) -> Vec<Wiring> {
        let unknown = self.unknown.into_iter().map(|name| {
            Wiring::settled(
                format!("{asker} leaving out {name}"),
                State::Skipped {
                    reason: unnamed(&name),
                },
            )
        });
        std::iter::once(self.wiring).chain(unknown).collect()
    }
}

/// What is said of `name`, left out of cross-seeding, that no indexer carries.
pub(super) fn unnamed(name: &str) -> String {
    format!("no indexer is named {name}, so none is left out for it")
}

/// `answering` over `capability` at `major`, where it speaks it and can be asked.
async fn asked(
    ctx: &Ctx,
    fillers: &Fillers,
    answering: &Filler,
    (capability, major): (&str, u32),
) -> Option<Restarting> {
    match spoken(ctx, answering, capability, major).await {
        Spoken::Over(adapter) => Some(Restarting::of(fillers, answering, adapter)),
        Spoken::Unanswered | Spoken::Not => None,
    }
}

/// What handing it came to, `ours` being what it was handed, as a report reads it.
async fn settled(
    ctx: &Ctx,
    tool: &Restarting,
    handed: Result<Handed, Failure>,
    ours: &str,
) -> State {
    match handed {
        Ok(Handed::Unchanged) => State::AlreadyWired,
        Ok(Handed::Changed) if ctx.dry_run => State::WouldWire {
            yours: None,
            ours: Some(ours.to_owned()),
        },
        Ok(Handed::OnRestart) if ctx.dry_run => tool.would(None, ours),
        handed => {
            let applied = handed.map(|handed| match handed {
                Handed::OnRestart => Applied::OnRestart,
                Handed::Unchanged | Handed::Changed => Applied::Now,
            });
            tool.taken_up(ctx, applied).await
        }
    }
}

/// The torrent client handed to the cross-seed tool: the first it reaches, or nothing
/// where it reaches none.
async fn client(ctx: &Ctx, tool: &Restarting, one: &Reaching<'_>, held: &Held) -> Option<Wiring> {
    let (filler, at, protocol) = one.clients.first()?;
    let connection = format!("{} adding to {}", one.asker.name, filler.name);
    let Some(credential) = held.of(&Holder::of(filler)) else {
        return Some(super::skipped(connection, &filler.name));
    };
    let given = CrossSeedClient {
        dry_run: ctx.dry_run,
        host: at.host.clone(),
        port: at.port,
        protocol: protocol.clone(),
        credential: credential.clone(),
    };
    let handed = crossseed::Adapter(tool.adapter().clone())
        .use_client(&given)
        .await;
    let ours = format!("{}:{}", at.host, at.port);
    Some(Wiring::settled(
        connection,
        settled(ctx, tool, handed, &ours).await,
    ))
}

/// Every indexer's feed but those the operator leaves out handed to the cross-seed tool, or
/// nothing where it reaches no indexer.
async fn indexers(
    ctx: &Ctx,
    fillers: &Fillers,
    tool: &Restarting,
    one: &Reaching<'_>,
) -> Option<Fed> {
    if one.indexers.is_empty() {
        return None;
    }
    let connection = searching(one);
    let excluded = match crate::settings::cross_seed_excluded(ctx) {
        Ok(excluded) => excluded,
        Err(why) => {
            let detail = format!("no indexer is handed over: {why}");
            return Some(Fed::kept_back(connection, State::Failed { detail }));
        }
    };
    let mut feeds = Vec::new();
    for indexer in &one.indexers {
        match fed(ctx, fillers, indexer).await {
            Ok(answered) => feeds.extend(answered),
            Err(state) => return Some(Fed::kept_back(connection, state)),
        }
    }
    let (left_out, feeds): (Vec<TorznabFeed>, Vec<TorznabFeed>) = feeds
        .into_iter()
        .partition(|feed: &TorznabFeed| excluded.iter().any(|name| same_indexer(name, &feed.name)));
    let unknown = excluded
        .into_iter()
        .filter(|name| !left_out.iter().any(|feed| same_indexer(name, &feed.name)))
        .collect();
    let ours = feeds
        .iter()
        .map(|feed| feed.name.clone())
        .collect::<Vec<_>>()
        .join(", ");
    let given = CrossSeedIndexers {
        dry_run: ctx.dry_run,
        indexers: feeds,
    };
    let handed = crossseed::Adapter(tool.adapter().clone())
        .use_indexers(&given)
        .await;
    Some(Fed {
        wiring: Wiring::settled(connection, settled(ctx, tool, handed, &ours).await),
        unknown,
    })
}

/// Whether the operator's `name` is the indexer's `named`, whichever case either is in.
fn same_indexer(name: &str, named: &str) -> bool {
    name.to_lowercase() == named.to_lowercase()
}

/// Each feed `indexer` answers, or why none is handed over.
async fn fed(ctx: &Ctx, fillers: &Fillers, indexer: &Filler) -> Result<Vec<TorznabFeed>, State> {
    let answering = fillers.fronting(indexer).unwrap_or(indexer);
    if !FEEDS.reached_at(answering.declares(FEEDS.capability, FEEDS.major)) {
        return Err(State::Skipped {
            reason: format!(
                "{} does not declare {}, so no indexer is handed over",
                indexer.name,
                FEEDS.named()
            ),
        });
    }
    let Spoken::Over(adapter) = spoken(ctx, answering, search::CAPABILITY, search::MAJOR).await
    else {
        return Err(State::Skipped {
            reason: format!(
                "{} cannot be asked over {}",
                indexer.name,
                search::CAPABILITY
            ),
        });
    };
    search::Adapter(adapter)
        .feeds()
        .await
        .map_err(|failure| crate::seed::unreached(&failure))
}

/// Every download client and curator handed to the announce watcher, or nothing where it
/// reaches none.
async fn destinations(
    ctx: &Ctx,
    watcher: &Restarting,
    one: &Reaching<'_>,
    held: &Held,
) -> Option<Wiring> {
    let connection = format!("{} delivering to every destination", one.asker.name);
    let mut given = Vec::new();
    for (filler, at, protocol) in &one.clients {
        let Some(credential) = held.of(&Holder::of(filler)) else {
            return Some(super::skipped(connection, &filler.name));
        };
        given.push(target(filler, at, protocol, credential.clone(), None));
    }
    for (curator, at, protocol, media) in &one.curators {
        let Some(key) = super::keys::minted_key(ctx, curator) else {
            return Some(super::skipped(connection, &curator.name));
        };
        given.push(target(
            curator,
            at,
            protocol,
            Credential::ApiKey(key),
            Some(media.clone()),
        ));
    }
    if given.is_empty() {
        return None;
    }
    let ours = given
        .iter()
        .map(|one| one.name.clone())
        .collect::<Vec<_>>()
        .join(", ");
    let handed = announce::Adapter(watcher.adapter().clone())
        .use_destinations(&AnnounceDestinations {
            dry_run: ctx.dry_run,
            destinations: given,
        })
        .await;
    Some(Wiring::settled(
        connection,
        settled(ctx, watcher, handed, &ours).await,
    ))
}

/// Every announce filter lemonfiber keeps handed to `watcher`, and each filter one was made
/// from that no longer stands as the take-over left it; nothing where none is kept or owed.
async fn filters(ctx: &Ctx, watcher: &Restarting, asker: &Cleared<'_>) -> Vec<Wiring> {
    let connection = format!("{} holding lemonfiber's filters", asker.name);
    let declared = asker
        .answering()
        .declares(MAKING_FILTERS.capability, MAKING_FILTERS.major);
    if !crate::automations::filters_concerned(ctx) {
        return Vec::new();
    }
    if !MAKING_FILTERS.reached_at(declared) {
        let reason = not_yet(asker.answering().brought_by().unwrap_or(&asker.id));
        return vec![Wiring::settled(connection, State::Skipped { reason })];
    }
    let watcher = announce::Adapter(watcher.adapter().clone());
    let handed = crate::automations::filters_handed(ctx, &watcher).await;
    let Settling {
        changed,
        short,
        astray,
    } = handed.unwrap_or_default();
    let state = match (short, changed) {
        (Some(detail), _) => State::Failed { detail },
        (None, true) if ctx.dry_run => State::WouldWire {
            yours: None,
            ours: Some("the filters lemonfiber keeps".to_owned()),
        },
        (None, true) => State::Wired,
        (None, false) => State::AlreadyWired,
    };
    std::iter::once(Wiring::settled(connection, state))
        .chain(astray.into_iter().map(|(name, reason)| {
            Wiring::settled(
                format!("{} leaving {name} as it is", asker.name),
                State::Skipped { reason },
            )
        }))
        .collect()
}

/// `filler`, reached at `at` in `protocol` with `credential`, as a destination filing
/// `media_type` where it is a curator.
fn target(
    filler: &Filler,
    at: &Address,
    protocol: &Protocol,
    credential: Credential,
    media_type: Option<String>,
) -> AnnounceTarget {
    AnnounceTarget {
        name: filler.name.clone(),
        protocol: protocol.clone(),
        host: at.host.clone(),
        port: at.port,
        credential,
        media_type,
    }
}
