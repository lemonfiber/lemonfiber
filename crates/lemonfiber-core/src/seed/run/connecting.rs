//! What lemonfiber makes of one service asking for what another fills.
//!
//! Decided by the contract the asker speaks, what it asked for and what the filler
//! speaks, and for a curator by the media it files, which decides what it comes to in the
//! asker. Never by which services they are, so any service speaking the same contract is
//! connected exactly as another that does.
//!
//! **Every credential crosses one gate.** A connection hands the asker the filler's
//! credential, and the indexer's also hands the filler the asker's; each is made only
//! where [`crate::wiring::crosses`] lets that credential reach the one receiving it, so
//! no pass judges for itself whom a credential may reach.
//!
//! **It answers for every asker speaking a contract it is paired by, and for no other.**
//! A curator speaking `library.curate` is told its download clients, one speaking
//! `indexer.pull` its aggregator, one speaking `indexer.search` its challenge solver, and
//! one speaking `indexer.search`, `request.intake`, `subtitles.fetch`, `quality.sync` or
//! `archive.extract` the curators, one speaking `torrent.crossseed` its torrent client and
//! every indexer's feed, and one speaking `release.announce` every download client and
//! curator it delivers to. An asker speaking
//! none of them — one of the stack's own services, or a plugin's that declares no
//! contract — is wired by the pass that reads what it needs, and that pass says where it
//! cannot: the credentials it reads out of another service's in [`super::crossing`], and
//! the request gate's routes in [`super::gate`].
//!
//! **A pair this table has no connection for is reported, never dropped.** Something
//! here fills what was asked for, and an operator reading a report that left it out
//! could not tell a filler nothing reaches from one lemonfiber forgot.

use lemonfiber_contract::capabilities::archive::extract;
use lemonfiber_contract::capabilities::download::{torrent, usenet};
use lemonfiber_contract::capabilities::indexer::{proxy, pull, search};
use lemonfiber_contract::capabilities::library::curate;
use lemonfiber_contract::capabilities::quality::sync;
use lemonfiber_contract::capabilities::release::announce;
use lemonfiber_contract::capabilities::request::intake;
use lemonfiber_contract::capabilities::subtitles::fetch;
use lemonfiber_contract::capabilities::torrent::crossseed;
use lemonfiber_manifest::ApiKind;

use crate::ports::media::Kind;
use crate::ports::service::{ApplicationKind, Protocol};
use crate::seed::{State, Wiring};
use crate::wiring::{Address, Ask, Filler, Fillers, Holder};

/// Usenet downloading, which a media-filing curator asks for.
const USENET: &str = usenet::CAPABILITY;

/// Torrent downloading, which a media-filing curator asks for.
const TORRENT: &str = torrent::CAPABILITY;

/// Curating a library, which the indexer, the request service, the subtitle finder and the
/// quality sync each ask of every service that does it.
const CURATES: &str = curate::CAPABILITY;

/// Searching across indexers, which a curator pulling its indexers asks of the service it
/// pulls from.
const SEARCHES: &str = search::CAPABILITY;

/// Solving a challenge, which the indexer asks of the service it fetches an indexer site
/// behind bot protection through.
const SOLVES: &str = proxy::CAPABILITY;

/// Television, as the stack manifest names the media a curator files.
pub(super) const TELEVISION: &str = Kind::Tv.media_type();
/// Film, likewise.
pub(super) const FILM: &str = Kind::Movies.media_type();
/// Music, likewise.
pub(super) const MUSIC: &str = ApplicationKind::Music.media_type();
/// Books, likewise.
pub(super) const BOOKS: &str = crate::ports::media::BOOKS;

/// Every capability an ask is answered for here, where its asker speaks a contract it is
/// paired by.
///
/// An ask for anything else, and one whose asker speaks no such contract, is connected by
/// the pass that wires it, which reports where it cannot, and is not reported here as
/// reached by nothing.
const ANSWERED: [&str; 5] = [USENET, TORRENT, CURATES, SEARCHES, SOLVES];

/// Every contract an asker is paired by, each with the capability of the asks it is paired
/// by it for: a curator is told its download clients over `library.curate`, a curator
/// pulling its indexers its aggregator over `indexer.pull`, the indexer its challenge
/// solver over `indexer.search`, a cross-seed tool its torrent client and its indexers over
/// `torrent.crossseed`, an announce watcher its destinations over `release.announce`, and each
/// of the rest the curators over its own.
const CONTRACTED: [(&str, &str, u32); 14] = [
    (USENET, curate::CAPABILITY, curate::MAJOR),
    (TORRENT, curate::CAPABILITY, curate::MAJOR),
    (SEARCHES, pull::CAPABILITY, pull::MAJOR),
    (SOLVES, search::CAPABILITY, search::MAJOR),
    (CURATES, extract::CAPABILITY, extract::MAJOR),
    (CURATES, fetch::CAPABILITY, fetch::MAJOR),
    (CURATES, search::CAPABILITY, search::MAJOR),
    (CURATES, intake::CAPABILITY, intake::MAJOR),
    (CURATES, sync::CAPABILITY, sync::MAJOR),
    (TORRENT, crossseed::CAPABILITY, crossseed::MAJOR),
    (SEARCHES, crossseed::CAPABILITY, crossseed::MAJOR),
    (USENET, announce::CAPABILITY, announce::MAJOR),
    (TORRENT, announce::CAPABILITY, announce::MAJOR),
    (CURATES, announce::CAPABILITY, announce::MAJOR),
];

/// The contract the asker is paired by for an ask of `capability`: one it speaks for asks
/// of that capability.
fn asking(asker: &Filler, capability: &str) -> Option<&'static str> {
    CONTRACTED
        .iter()
        .find(|(asked, contract, major)| *asked == capability && asker.contracted(contract, *major))
        .map(|(_, contract, _)| *contract)
}

/// What one asker and one filler come to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Connection {
    /// The filler, registered in the asker as a download client of this kind.
    DownloadClient(Protocol),
    /// The filler, registered in the indexer as an application of this kind, so the
    /// indexer pushes it what it searches.
    Application(ApplicationKind),
    /// The filler, handed the requests the request service accepts for the kind of video
    /// it fetches.
    Fulfilment {
        /// The kind of video it fetches.
        kind: Kind,
    },
    /// The filler, watched by the subtitle finder as this kind.
    Subtitles(Kind),
    /// The filler, whose quality profiles the quality sync holds to the preset chosen for
    /// this kind.
    Quality(Kind),
    /// The filler, told to the asker as an aggregator it pulls indexers from, with the
    /// filler's own key to read it with: where the filler's app sync serves the media the
    /// asker files, only once the filler answers that it has no app sync.
    Aggregator {
        /// Whether the asker answers in the Servarr API, filing media an indexer's app sync
        /// serves.
        synced: bool,
    },
    /// The filler, told to the indexer as a challenge solver it fetches through, under the
    /// tag that sends an indexer site through it.
    Solver,
    /// The filler, whose every indexer's feed the asker searches.
    Feeds,
    /// The filler, a curator the asker delivers to in its own API, filing this media.
    Destination {
        /// The API it answers in.
        protocol: Protocol,
        /// The media it files.
        media: String,
    },
    /// The filler, whose completed downloads the extractor unpacks and hands back to it.
    Extraction {
        /// The media it files.
        media: String,
        /// The category its downloads are filed under.
        category: String,
    },
}

impl Connection {
    /// Whether making it hands the filler the asker's own credential.
    ///
    /// The indexer gives every application it syncs its own API key, and that key opens
    /// every indexer it holds. Every other connection hands the asker the filler's
    /// credential, which is the filler's to give.
    const fn hands_over_the_askers_key(&self) -> bool {
        matches!(self, Self::Application(_))
    }

    /// Whether the asker hands the filler the addresses it fetches, straight to the
    /// filler and past any adapter's screen, so only a fenced filler is told about.
    const fn fetches_for_the_asker(&self) -> bool {
        matches!(self, Self::Solver)
    }
}

/// Why one asker and one filler come to nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unmade {
    /// The filler names no API of its own, so there is nothing lemonfiber could tell the
    /// asker about it in.
    NoNative,
    /// The filler names an API of its own and no port it answers on beside the others.
    NoPort,
    /// Nothing in this table connects the contract the asker speaks to what the filler
    /// speaks.
    Unpaired,
    /// The filler is a curator the request gate would ask, and nothing in front of it
    /// speaks the curator's contract.
    Uncontracted,
    /// The two are connected for some media, and the filler files none of them.
    Files,
    /// The connection would hand the asker's own credential to a filler the gate does
    /// not let it reach.
    Withheld,
    /// Every connection here hands the asker the filler's credential, and the gate does
    /// not let it reach this asker.
    Asked,
    /// The asker would hand the filler the addresses it fetches, and the filler does not
    /// run inside the fence.
    Unfenced,
}

/// An asker the gate let every credential its connection hands it reach.
///
/// Built only in [`made`], where the gate is asked, so whatever takes one — the
/// indexer's sync, the subtitle finder, anything that reads a credential to hand an
/// asker — is never handed a service the gate refused to give one to.
///
/// It reads as the service that asked, which every report names; [`Cleared::answering`]
/// is the service asked for it, the adapter in front of it where one of its plugin fronts
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cleared<'a> {
    /// The service that asked.
    named: &'a Filler,
    /// The service asked for it.
    answering: &'a Filler,
}

impl<'a> Cleared<'a> {
    /// The service asked for the asker: the adapter that fronts it, or the asker itself.
    pub(super) const fn answering(&self) -> &'a Filler {
        self.answering
    }
}

impl std::ops::Deref for Cleared<'_> {
    type Target = Filler;

    fn deref(&self) -> &Filler {
        self.named
    }
}

/// One asker, one of the services that fills what it asked for, and what lemonfiber
/// makes of the two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Pairing<'a> {
    /// The service that asks.
    pub(super) asker: &'a Filler,
    /// What it asked for.
    pub(super) ask: &'a Ask,
    /// One service that answers.
    pub(super) filler: &'a Filler,
    /// The connection, with where the filler is reached for it and the asker as the gate
    /// cleared it, or why there is none.
    pub(super) made: Result<(Connection, &'a Address, Cleared<'a>), Unmade>,
}

/// The connection the table holds for `asker`, paired by `contract`, asking for
/// `capability` of a filler speaking `filler` and filing `media`.
///
/// A curator comes to whatever its media makes it in the asker, through the same
/// mapping each asker's own pass uses.
fn connection(
    contract: &str,
    capability: &str,
    filler: ApiKind,
    media: &[String],
    asker: &Filler,
) -> Result<Connection, Unmade> {
    match (contract, capability, filler) {
        (curate::CAPABILITY | announce::CAPABILITY, USENET, ApiKind::Sabnzbd | ApiKind::Nzbget)
        | (
            curate::CAPABILITY | crossseed::CAPABILITY | announce::CAPABILITY,
            TORRENT,
            ApiKind::Qbittorrent | ApiKind::Transmission,
        ) => Ok(Connection::DownloadClient(Protocol(
            filler.name().to_owned(),
        ))),
        (crossseed::CAPABILITY, SEARCHES, _) => Ok(Connection::Feeds),
        (announce::CAPABILITY, CURATES, ApiKind::Servarr) => media
            .first()
            .map(|kind| Connection::Destination {
                protocol: Protocol(filler.name().to_owned()),
                media: kind.clone(),
            })
            .ok_or(Unmade::Files),
        (search::CAPABILITY, CURATES, ApiKind::Servarr) => {
            super::applications::application_kind(media)
                .map(Connection::Application)
                .ok_or(Unmade::Files)
        }
        (fetch::CAPABILITY, CURATES, ApiKind::Servarr) => Kind::of_declared(media)
            .map(Connection::Subtitles)
            .ok_or(Unmade::Files),
        (sync::CAPABILITY, CURATES, ApiKind::Servarr) => Kind::of_declared(media)
            .map(Connection::Quality)
            .ok_or(Unmade::Files),
        (pull::CAPABILITY, SEARCHES, _) => Ok(Connection::Aggregator {
            synced: synced(asker),
        }),
        (search::CAPABILITY, SOLVES, ApiKind::Flaresolverr) => Ok(Connection::Solver),
        (extract::CAPABILITY, CURATES, ApiKind::Servarr) => media
            .first()
            .and_then(|kind| {
                super::clients::category_for(kind).map(|category| Connection::Extraction {
                    media: kind.clone(),
                    category: category.value,
                })
            })
            .ok_or(Unmade::Files),
        _ => Err(Unmade::Unpaired),
    }
}

/// Whether the indexer's application sync reaches `asker`: a curator answering in the
/// Servarr API, filing media that sync covers.
fn synced(asker: &Filler) -> bool {
    asker.talks_in() == Some(ApiKind::Servarr)
        && super::applications::application_kind(&asker.media_types).is_some()
}

/// Every asker paired with each service that fills what it asked for, for the asks
/// answered here: the upstream it fronts, where that service is an adapter, since the
/// asker is told about a service in that service's own API. An asker an adapter of its
/// plugin fronts is paired by the contract that adapter speaks, and the adapter is asked.
///
/// An ask whose asker is not on this machine is passed over: the operator took it out of
/// lemonfiber's hands, and a pass that wrote nothing to it has nothing to say about it.
pub(super) fn pairings(fillers: &Fillers) -> Vec<Pairing<'_>> {
    asked(fillers)
        .map(|(asker, answering, contract, ask, filler)| Pairing {
            asker,
            ask,
            filler,
            made: made(fillers, (asker, answering, contract), ask, filler),
        })
        .collect()
}

/// Every asker, the service asked for it, the contract it is paired by, its ask and each
/// service that fills it, for the asks answered here.
fn asked(
    fillers: &Fillers,
) -> impl Iterator<Item = (&Filler, &Filler, &'static str, &Ask, &Filler)> {
    fillers.asks().iter().flat_map(move |ask| {
        let paired = ANSWERED
            .contains(&ask.capability.as_str())
            .then(|| fillers.service(&ask.by))
            .flatten()
            .and_then(|asker| {
                let answering = fillers.fronting(asker).unwrap_or(asker);
                asking(answering, &ask.capability).map(|contract| (asker, answering, contract))
            });
        paired
            .into_iter()
            .flat_map(move |(asker, answering, contract)| {
                ask.fillers.iter().map(move |filler| {
                    let filler = fillers.fronted_by(filler).unwrap_or(filler);
                    (asker, answering, contract, ask, filler)
                })
            })
    })
}

/// One credential a connection made for a third-party plugin's ask would carry, which
/// crosses to it only on a grant the operator gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Carried {
    /// The plugin whose service asks.
    pub(crate) plugin: String,
    /// The plugin's service that asks.
    pub(crate) asks: String,
    /// What it asks for.
    pub(crate) capability: String,
    /// The setting the credential is held under.
    pub(crate) credential: String,
    /// The service whose credential it is.
    pub(crate) of: String,
}

/// Every credential a connection made for one of a third-party plugin's asks would carry,
/// as the wiring `fillers` holds settles it: each pairing that comes to a connection once
/// the credential is let cross, and only a grant lets it.
pub(crate) fn carried(fillers: &Fillers) -> Vec<Carried> {
    asked(fillers)
        .filter_map(|(asker, answering, contract, ask, filler)| {
            let Holder::ThirdParty(plugin) = answering.holder() else {
                return None;
            };
            if crate::wiring::crosses(filler.holder(), answering.holder()) {
                return None;
            }
            let credential = fillers.credential(filler)?;
            shaped(fillers, (asker, answering, contract), ask, filler).ok()?;
            Some(Carried {
                plugin: plugin.to_owned(),
                asks: asker.id.clone(),
                capability: ask.capability.clone(),
                credential,
                of: filler.id.clone(),
            })
        })
        .collect()
}

/// What one asker, asked through `answering` and paired by `contract`, and one filler come
/// to.
fn made<'a>(
    fillers: &'a Fillers,
    (asker, answering, contract): (&'a Filler, &'a Filler, &'static str),
    ask: &Ask,
    filler: &'a Filler,
) -> Result<(Connection, &'a Address, Cleared<'a>), Unmade> {
    let handed = fillers.hands(filler, answering)
        || (contract == intake::CAPABILITY
            && ask.capability == CURATES
            && crate::wiring::crosses(Holder::Stack, answering.holder()));
    if !handed {
        return Err(Unmade::Asked);
    }
    shaped(fillers, (asker, answering, contract), ask, filler)
}

/// What one asker and one filler come to once the filler's credential is let reach the
/// asker.
fn shaped<'a>(
    fillers: &'a Fillers,
    (asker, answering, contract): (&'a Filler, &'a Filler, &'static str),
    ask: &Ask,
    filler: &'a Filler,
) -> Result<(Connection, &'a Address, Cleared<'a>), Unmade> {
    let cleared = Cleared {
        named: asker,
        answering,
    };
    if contract == intake::CAPABILITY && ask.capability == CURATES {
        let (made, at) = fulfilment(fillers, filler)?;
        return Ok((made, at, cleared));
    }
    let speaks = filler.talks_in().ok_or(Unmade::NoNative)?;
    let at = filler.address.as_ref().ok_or(Unmade::NoPort)?;
    let made = connection(
        contract,
        &ask.capability,
        speaks,
        &filler.media_types,
        asker,
    )?;
    if made.hands_over_the_askers_key()
        && !crate::wiring::crosses(answering.holder(), filler.holder())
    {
        return Err(Unmade::Withheld);
    }
    if made.fetches_for_the_asker() && !filler.fenced {
        return Err(Unmade::Unfenced);
    }
    Ok((made, at, cleared))
}

/// What a curator comes to in the request service: the requests for the kind of video it
/// files, which the request gate asks of it over `library.curate`, reached at the adapter
/// that speaks it, so whatever API the curator itself answers in. The request service is
/// handed a token of the gate's and nothing of the curator's, so whose the curator is
/// decides nothing the stack's credential reaching the request service does not.
fn fulfilment<'a>(
    fillers: &'a Fillers,
    filler: &'a Filler,
) -> Result<(Connection, &'a Address), Unmade> {
    let kind = Kind::of_declared(&filler.media_types).ok_or(Unmade::Files)?;
    let adapter = curators_adapter(fillers, filler).ok_or(Unmade::Uncontracted)?;
    let at = adapter.address.as_ref().ok_or(Unmade::NoPort)?;
    Ok((Connection::Fulfilment { kind }, at))
}

/// The service speaking `library.curate` for the curator `filler`: the adapter of its
/// plugin in front of it, or the curator itself where it speaks it.
pub(super) fn curators_adapter<'a>(fillers: &'a Fillers, filler: &'a Filler) -> Option<&'a Filler> {
    let speaking = |one: &&Filler| one.contracted(curate::CAPABILITY, curate::MAJOR);
    fillers
        .fronting(filler)
        .filter(speaking)
        .or_else(|| Some(filler).filter(speaking))
}

/// Every pairing that comes to nothing, each reported naming what fills and what asked.
///
/// Except where the filler reaches the asker itself: it asks for something the asker
/// fills, so the two are connected from the filler's end, by the pass that answers that
/// ask, and saying the pair is reached by nothing would be wrong about it. A pair whose
/// every pairing from the filler's end comes to nothing as well is reported all the same.
pub(super) fn unmatched(fillers: &Fillers) -> Vec<Wiring> {
    let paired = pairings(fillers);
    paired
        .iter()
        .filter(|pairing| !made_from_its_end(fillers, &paired, pairing))
        .filter_map(|pairing| {
            let why = *pairing.made.as_ref().err()?;
            let state = ungranted(fillers, pairing, why).unwrap_or_else(|| State::Unmatched {
                reason: reason(pairing, why),
            });
            Some(Wiring::settled(
                format!("{} into {}", pairing.filler.name, pairing.asker.name),
                state,
            ))
        })
        .collect()
}

/// What a pairing refused for want of a grant comes to where the grant is all it wants:
/// its asker is a third-party plugin's, the filler holds a credential, and the two come to
/// a connection once that credential is let cross.
fn ungranted(fillers: &Fillers, pairing: &Pairing<'_>, why: Unmade) -> Option<State> {
    if why != Unmade::Asked {
        return None;
    }
    let answering = fillers.fronting(pairing.asker).unwrap_or(pairing.asker);
    let Holder::ThirdParty(plugin) = answering.holder() else {
        return None;
    };
    let contract = asking(answering, &pairing.ask.capability)?;
    shaped(
        fillers,
        (pairing.asker, answering, contract),
        pairing.ask,
        pairing.filler,
    )
    .ok()?;
    let credential = fillers.credential(pairing.filler)?;
    Some(State::NotGranted {
        cure: crate::plugin::grant_command(plugin, &credential),
        credential,
    })
}

/// Whether the pair `pairing` names is connected from the filler's end: it asks for
/// something the asker fills, and either nothing in `paired` pairs the two from that end,
/// so another pass answers the ask, or something there comes to a connection.
fn made_from_its_end(fillers: &Fillers, paired: &[Pairing<'_>], pairing: &Pairing<'_>) -> bool {
    let mut reverse = paired
        .iter()
        .filter(|other| other.asker.id == pairing.filler.id && other.filler.id == pairing.asker.id)
        .peekable();
    from_its_end(fillers, pairing)
        && (reverse.peek().is_none() || reverse.any(|other| other.made.is_ok()))
}

/// Whether the filler asks for something the asker fills, itself or through the adapter
/// in front of it.
pub(super) fn from_its_end(fillers: &Fillers, pairing: &Pairing<'_>) -> bool {
    fillers.asks().iter().any(|ask| {
        ask.by == pairing.filler.id
            && ask
                .fillers
                .iter()
                .any(|one| fillers.fronted_by(one).unwrap_or(one).id == pairing.asker.id)
    })
}

/// Why a pairing comes to nothing, in the operator's terms.
fn reason(pairing: &Pairing<'_>, why: Unmade) -> String {
    let (filler, asker) = (&pairing.filler.name, &pairing.asker.name);
    let fills = format!(
        "{filler} fills {}, which {asker} asks for,",
        pairing.ask.capability
    );
    match why {
        Unmade::NoNative => format!(
            "{fills} and names no API of its own that lemonfiber could tell {asker} about it in"
        ),
        Unmade::NoPort => {
            format!("{fills} and does not say which port it answers on inside the stack's network")
        }
        Unmade::Unpaired => format!(
            "{fills} and nothing in lemonfiber tells {asker} about a service answering in \
             {filler}'s API"
        ),
        Unmade::Uncontracted => format!(
            "{fills} and nothing in front of it speaks {CURATES}, which the request gate asks a \
             curator over"
        ),
        Unmade::Files if pairing.filler.media_types.is_empty() => format!(
            "{fills} and names no media it files, so lemonfiber cannot say what to hand {asker}"
        ),
        Unmade::Files => format!(
            "{fills} and files {}, which lemonfiber does not hand {asker}",
            pairing.filler.media_types.join(" and ")
        ),
        Unmade::Withheld if matches!(pairing.filler.holder(), Holder::ThirdParty(_)) => format!(
            "{fills} and is a third-party plugin's service; {asker} hands every service it \
             registers its own API key, which opens every indexer it holds, so lemonfiber does \
             not register a third-party plugin's service in it"
        ),
        Unmade::Withheld => format!(
            "{fills} and {asker} is a third-party plugin's service; {asker} hands every service \
             it registers its own API key, and a third-party plugin's credential is handed only \
             to its own plugin's services"
        ),
        Unmade::Asked if matches!(pairing.asker.holder(), Holder::ThirdParty(_)) => format!(
            "{fills} and {asker} is a third-party plugin's service, which is handed another \
             service's credential only where the operator granted it in an install or update"
        ),
        Unmade::Asked => format!(
            "{fills} and is a third-party plugin's service, whose credential is handed only to \
             the stack's own services and to its own plugin's"
        ),
        Unmade::Unfenced => format!(
            "{fills} and is not fenced; {asker} would hand it the addresses it fetches, past any \
             adapter's screen, so lemonfiber tells {asker} only about a fenced solver"
        ),
    }
}

#[cfg(test)]
mod tests;
