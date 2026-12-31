//! The keys the core makes at the media server for the services it builds, kept out by the
//! stream guard in front of it: each named to the guard by its SHA-256 alone, and never
//! handed to it.
//!
//! A guard is told of them from minor `1` of `stream.guard`. One at minor `0` is handed
//! neither a key's SHA-256, nor a token field, nor where a member is told apart, and
//! refuses none of the keys, which the doctor says.

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::stream::guard;

pub(crate) mod made;
pub(crate) mod turn;

use made::{Listing, Record};
use turn::Turn;

use super::targets::{declined_server, spoken, MediaServer, Spoken};
use super::Ctx;
use crate::app_keys::MINTED_FOR;
use crate::doctor::keeping_out::Contested;
use crate::ports::digest::sha256;
use crate::ports::service::{Failure, Guarded, Guarding};
use crate::wiring::{Filler, Fillers};

/// The minor of `stream.guard` a guard keeps keys out from.
const MINOR: u32 = 1;

/// Why a key is handed to nobody while the guard cannot be told of it.
const UNTOLD: &str = "the stream guard could not be told to refuse the new key";

/// What the guard is told `key` by, as a service sends it: without what stands around it.
fn named(key: &str) -> String {
    sha256(key.trim())
}

/// Whether `guarding` speaks the minor a guard keeps keys out from.
pub(crate) fn keeps(guarding: &Filler) -> bool {
    guarding
        .declares(guard::CAPABILITY, guard::MAJOR)
        .is_some_and(|minor| minor >= MINOR)
}

/// The command that chooses `one` as the stream guard.
pub(crate) fn choose(one: &Filler) -> String {
    format!("lemonfiber wiring fill {} {}", guard::CAPABILITY, one.id)
}

/// Why no stream guard is told anything while several could be and none is chosen, naming
/// each, with the command that chooses the first: nothing where one is, and where
/// lemonfiber manages fewer than two.
pub(crate) fn undecided(fillers: &Fillers) -> Option<Contested> {
    let contesting = fillers.contesting(guard::CAPABILITY);
    let choosing = choose(contesting.first()?);
    let named: Vec<&str> = contesting.iter().map(|one| one.id.as_str()).collect();
    let said = format!(
        "{} each guard the media server's streams and none is chosen; choose one of them, as \
         with {choosing}",
        named.join(" and ")
    );
    Some(Contested { said, choosing })
}

/// Each stream guard the operator declared unmanaged.
fn guards_unmanaged(fillers: &Fillers) -> impl Iterator<Item = &Filler> {
    fillers
        .unmanaged()
        .filter(|one| one.provides.iter().any(|name| name == guard::CAPABILITY))
}

/// A key just made, with where and for whom.
pub(crate) struct New<'a> {
    /// The name it is filed under.
    pub(crate) app: &'static str,
    /// The media server it was made at.
    pub(crate) server: &'a MediaServer,
    /// The key itself.
    pub(crate) key: &'a str,
}

/// Remember every key of `filed`, which `server` lists under the name `app`, before any of
/// them is revoked or replaced.
///
/// # Errors
///
/// Why they could not be remembered.
pub(crate) fn remembered(
    ctx: &Ctx,
    server: &MediaServer,
    app: &str,
    filed: &[String],
) -> Result<(), String> {
    if filed.is_empty() {
        return Ok(());
    }
    made::changed(ctx, |record| {
        for key in filed {
            record.made(app, server.id(), &named(key));
        }
        record.bounded();
    })
    .map(drop)
}

/// Remember the key `new` and have the stream guard keep it out, before anything is handed
/// it, in the turn `_turn`: what to say of a guard that was not told, and of older keys let
/// go of. No guard is told where none is here, it speaks minor `0`, or it holds no envelope
/// yet and so lets nobody in, nor one the operator declared unmanaged, which is theirs. With
/// several and none chosen no key may be handed out: each still enforces what it was last
/// handed, and would let the new one through.
///
/// # Errors
///
/// Why the key could not be remembered, or the guard not be told, where it is one to tell.
pub(crate) async fn kept_out(
    ctx: &Ctx,
    fillers: &Fillers,
    new: &New<'_>,
    _turn: &Turn,
) -> Result<Vec<String>, String> {
    let key = named(new.key);
    let remembering = |held: &[String]| {
        made::changed(ctx, |record| {
            record.kept_already(held);
            record.made(new.app, new.server.id(), &key);
            record.bounded();
        })
        .map_err(|why| format!("{UNTOLD}: {why}"))
    };
    let mut record = remembering(&[])?;
    if let Some((guarding, _)) = fillers.filling(guard::CAPABILITY) {
        if keeps(guarding) {
            let asked = spoken(ctx, guarding, guard::CAPABILITY, guard::MAJOR);
            let Spoken::Over(adapter) = Box::pin(asked).await else {
                return Err(format!("{UNTOLD}: it does not answer over its contract"));
            };
            record = told(&guard::Adapter(adapter), record, &key, &remembering).await?;
        }
    } else if let Some(contested) = undecided(fillers) {
        return Err(format!("{UNTOLD}: {}", contested.said));
    }
    Ok(guards_unmanaged(fillers)
        .map(|one| unowned(one, &[(new.app, key.clone())]))
        .chain(record.said_let_go())
        .collect())
}

/// Have `guard` keep the key with SHA-256 `key` out with every other remembered, each it
/// keeps out already taken in as `remembering` does, and answer that it does; `record` as it
/// then stands.
async fn told(
    guard: &dyn Guarding,
    record: Record,
    key: &str,
    remembering: &(dyn Fn(&[String]) -> Result<Record, String> + Sync),
) -> Result<Record, String> {
    let untold = |failure: &Failure| format!("{UNTOLD}: {failure}");
    let Some(mut held) = guard.guarding().await.map_err(|why| untold(&why))? else {
        return Ok(record);
    };
    if held.kept_out.iter().any(|one| one == key) {
        return Ok(record);
    }
    let let_go = record.let_go;
    let mut record = remembering(&held.kept_out)?;
    record.let_go += let_go;
    held.kept_out = record.hashes();
    guard.guard(&held).await.map_err(|why| untold(&why))?;
    let enforced = guard.guarding().await.map_err(|why| untold(&why))?;
    unrefused(&held, enforced.as_ref()).map_or(Ok(record), |why| Err(format!("{UNTOLD}: {why}")))
}

/// An envelope as a guard is handed it, and what is to be said beside how that comes out.
pub(crate) struct Fitted {
    /// The envelope.
    pub(crate) envelope: Guarded,
    /// Whether every server in use that lemonfiber set up listed what it holds.
    pub(crate) whole: bool,
    /// Why the keys it names could not be remembered.
    pub(crate) forgotten: Option<String>,
    /// What is said of older keys let go of.
    pub(crate) let_go: Option<String>,
}

/// `envelope` as `guarding` is handed it, which enforces `held` now, in the turn `_turn`. It
/// names every key remembered, those `held` names and those a media server lists taken in;
/// and where `guarding` speaks minor `0`, no key, no token field and no path a member is told
/// apart at.
pub(crate) async fn fitted(
    ctx: &Ctx,
    (fillers, guarding): (&Fillers, &Filler),
    held: Option<&Guarded>,
    mut envelope: Guarded,
    _turn: &Turn,
) -> Fitted {
    if !keeps(guarding) {
        envelope.kept_out.clear();
        envelope.declared.token.fields.clear();
        envelope.declared.token.known_at = None;
        return Fitted {
            envelope,
            whole: true,
            forgotten: None,
            let_go: None,
        };
    }
    let filed = Box::pin(filed(ctx, fillers)).await;
    let held = held.map_or(&[][..], |held| held.kept_out.as_slice());
    let taking = |record: &mut Record| {
        record.kept_already(held);
        for listing in &filed.listings {
            record.read(listing);
        }
        record.bounded();
    };
    let (record, forgotten) = match made::changed(ctx, taking) {
        Ok(record) => (record, None),
        Err(why) => {
            let mut record = Record::default();
            taking(&mut record);
            (record, Some(why))
        }
    };
    envelope.kept_out = record.hashes();
    Fitted {
        envelope,
        whole: filed.whole,
        forgotten,
        let_go: record.said_let_go(),
    }
}

/// The keys the media servers here list under a name of the core's own.
pub(crate) struct Filed {
    /// What each server that answered lists.
    pub(crate) listings: Vec<Listing>,
    /// Whether each server in use that lemonfiber set up listed what it holds.
    pub(crate) whole: bool,
}

/// Every key filed under a name of the core's own at a media server here: the one the
/// household watches from, the one it signs in through and the one the decline service acts
/// on, which need not be one server, and each other one lemonfiber set up. One of the three
/// that does not list them is counted where lemonfiber set it up, which alone it can make a
/// key at, and another was not chosen in its place, which stopped it.
pub(crate) async fn filed(ctx: &Ctx, fillers: &Fillers) -> Filed {
    let watched = fillers
        .filling(serve::CAPABILITY)
        .and_then(|(one, _)| MediaServer::at(fillers, one));
    let using = [watched, MediaServer::of(fillers), declined_server(fillers)];
    let others = set_up(ctx, fillers);
    let ours: Vec<String> = others.iter().map(|one| one.id().to_owned()).collect();
    let used = using.into_iter().flatten().map(|one| (one, true));
    let mut asked: Vec<String> = Vec::new();
    let mut filed = Filed {
        listings: Vec::new(),
        whole: true,
    };
    for (server, used) in used.chain(others.into_iter().map(|one| (one, false))) {
        if asked.iter().any(|one| one == server.id()) {
            continue;
        }
        asked.push(server.id().to_owned());
        if let Some(keys) = listed(ctx, &server).await {
            let server = server.id().to_owned();
            filed.listings.push(Listing { server, keys });
        } else if used && ours.iter().any(|one| one == server.id()) {
            filed.whole &= stopped(fillers, &server);
        }
    }
    filed
}

/// Whether another media server was chosen in the place of `server`, which stopped it.
pub(crate) fn stopped(fillers: &Fillers, server: &MediaServer) -> bool {
    fillers.passed_over(&server.filler) || fillers.passed_over(fillers.behind(&server.filler))
}

/// Each media server here that lemonfiber set up, once.
pub(crate) fn set_up(ctx: &Ctx, fillers: &Fillers) -> Vec<MediaServer> {
    let mut servers: Vec<MediaServer> = Vec::new();
    for one in fillers.services() {
        let Some(server) = MediaServer::at(fillers, one) else {
            continue;
        };
        let ours = server.claimed() || server.recorded_password(ctx).is_some();
        if ours && servers.iter().all(|known| known.id() != server.id()) {
            servers.push(server);
        }
    }
    servers
}

/// Every key `server` lists under a name of the core's own, as that name and the key's
/// SHA-256; nothing where they cannot be read.
async fn listed(ctx: &Ctx, server: &MediaServer) -> Option<Vec<(&'static str, String)>> {
    let client = server.administering(ctx).await?;
    let mut keys = Vec::new();
    for app in MINTED_FOR {
        let held = client.filed_as(app).await.ok()?;
        keys.extend(held.iter().map(|key| (*app, named(key))));
    }
    Some(keys)
}

/// A stream guard the operator declared unmanaged, which is told of no key.
pub(crate) struct Theirs {
    /// What it is called.
    pub(crate) name: String,
    /// What is said of it.
    pub(crate) said: String,
}

/// Each stream guard the operator declared unmanaged, with every key a media server lists
/// for it to refuse; none where no key is listed.
pub(crate) async fn theirs(ctx: &Ctx, fillers: &Fillers) -> Vec<Theirs> {
    if guards_unmanaged(fillers).next().is_none() {
        return Vec::new();
    }
    let filed = Box::pin(filed(ctx, fillers)).await;
    let keys: Vec<(&'static str, String)> = filed
        .listings
        .into_iter()
        .flat_map(|one| one.keys)
        .collect();
    guards_unmanaged(fillers)
        .filter(|_| !keys.is_empty())
        .map(|one| Theirs {
            name: one.name.clone(),
            said: unowned(one, &keys),
        })
        .collect()
}

/// What is said of `one`, a guard the operator declared unmanaged, for `keys`.
fn unowned(one: &Filler, keys: &[(&'static str, String)]) -> String {
    let keys: Vec<String> = keys
        .iter()
        .map(|(app, key)| format!("SHA-256 {key}, filed as {app}"))
        .collect();
    format!(
        "you declared {} unmanaged, so lemonfiber does not tell it to refuse the keys it made at \
         the media server for its own services, and each works through that guard unless you \
         have it refuse it: {}",
        one.name,
        keys.join("; ")
    )
}

/// What is said of the guard in force for as long as a restore leaves it owed what it enforces,
/// with the command that hands it over; nothing otherwise. No guard is asked but after a restore.
pub(crate) async fn closed(ctx: &Ctx, fillers: &Fillers) -> Option<String> {
    let (guarding, _) = fillers
        .filling(guard::CAPABILITY)
        .filter(|_| made::kept(ctx).owed)?;
    let asked = Box::pin(spoken(ctx, guarding, guard::CAPABILITY, guard::MAJOR)).await;
    let empty = match asked {
        Spoken::Over(adapter) => {
            matches!(guard::Adapter(adapter).guarding().await, Ok(None))
        }
        Spoken::Unanswered | Spoken::Not => false,
    };
    let name = &guarding.name;
    Some(if empty {
        format!(
            "{name} holds nothing to enforce since a restore, so it lets nobody in until it is \
             handed that: lemonfiber seed"
        )
    } else {
        format!(
            "{name} was not handed what it enforces since a restore, so it may let nobody in, or \
             go by an older list, until it is: lemonfiber seed"
        )
    })
}

/// Each guard here beside the one in force that answers enforcing an envelope, which nothing
/// is told of any more: none where none is in force, nor one the operator declared unmanaged.
pub(crate) async fn beside<'f>(ctx: &Ctx, fillers: &'f Fillers) -> Vec<&'f Filler> {
    let Some((guarding, _)) = fillers.filling(guard::CAPABILITY) else {
        return Vec::new();
    };
    let others = fillers.services().filter(|one| {
        one.id != guarding.id && one.provides.iter().any(|name| name == guard::CAPABILITY)
    });
    let mut holding = Vec::new();
    for one in others {
        let asked = Box::pin(spoken(ctx, one, guard::CAPABILITY, guard::MAJOR)).await;
        if let Spoken::Over(adapter) = asked {
            if matches!(guard::Adapter(adapter).guarding().await, Ok(Some(_))) {
                holding.push(one);
            }
        }
    }
    holding
}

/// What is said of `one`, a guard [`beside`] answers.
pub(crate) fn untold(one: &Filler) -> String {
    format!(
        "{} still enforces what it was last handed and is told of no change, since another \
         guard is in force: a media server key lemonfiber made since passes it",
        one.name
    )
}

/// Why `held`, what a guard enforces once it was handed `wanted`, is not what it was
/// handed: nothing where it refuses every key it was told of.
pub(crate) fn unrefused(wanted: &Guarded, held: Option<&Guarded>) -> Option<String> {
    let refused = held.map_or(&[][..], |held| held.kept_out.as_slice());
    let missing = wanted
        .kept_out
        .iter()
        .filter(|key| !refused.contains(key))
        .count();
    (missing > 0).then(|| {
        format!(
            "the stream guard enforces what it was handed and does not refuse {missing} of \
             lemonfiber's own keys"
        )
    })
}

#[cfg(test)]
mod tests;
