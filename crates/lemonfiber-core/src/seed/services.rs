//! The connections that are not download clients.
//!
//! Indexers pushed to the services that search them, and the media server made the
//! identity source for requests — each a one-off shape rather than a variation on wiring
//! a client.

use super::{
    observe_or_skip, observe_or_untold, same_base_url, unreached, wire_one, AppSync, Application,
    Journal, MediaServer, Naming, Random, Requests, State, Wiring, ADMIN,
};
use crate::instant::Instant;
use crate::ports::media::Kind;
use crate::ports::service::{
    Credential, Endpoint, Failure, FulfilmentTarget, IdentitySource, Protocol,
    RegisteredApplication, RegisteredTarget, TargetFiling,
};
use crate::secret;

mod handing;
mod telling;

pub use handing::{Carried, Handing};
pub use telling::wire_household_telling;
pub(crate) use telling::{observed_telling, said, wanted_telling, TELLING};

/// Hand the request service the curators that fulfil what the household asks for.
///
/// Until it is told, the request service knows of no curator: a request is accepted
/// and no downloader ever hears about it. It does not discover them.
///
/// Only the curators actually in the stack are offered, and that is the half worth
/// stating — the request service offers what its targets can deliver, so television
/// is not offered where no curator files it. A curator that is absent is simply
/// never handed over.
///
/// One already held is matched by where it is reached, never by its label. Held there
/// with the key it should present, it is left as it is. Held there with another key, or
/// held where it was reached before (`moved_from`), it is moved in place: its endpoint
/// and key are rewritten and everything the operator chose about it stays, so requests
/// already tied to it stay tied to it. Either way, where it fetches at a quality profile
/// or files into a root folder its curator does not hold, as `fetchable` names what the
/// curator of each kind holds, that one is replaced with the one `wanted` names, and one
/// the curator holds is kept.
pub async fn wire_fulfilment_targets(
    requests: &dyn Requests,
    wanted: &[FulfilmentTarget],
    fetchable: &[Fetchable],
    journal: &mut Journal,
    at: Instant,
    rehearsing: bool,
) -> Vec<Wiring> {
    // Read as the owner, which a rehearsal is not: it opens no session, so the answer
    // comes back unauthorised and each wanted target says it could not be told rather
    // than naming a credential fault nobody has.
    let existing = match observe_or_untold(
        requests.fulfilment_targets().await,
        wanted,
        described_target,
        rehearsing,
    ) {
        Ok(existing) => existing,
        Err(skipped) => return skipped,
    };

    let mut wirings = Vec::new();
    for target in wanted {
        let here = held_at(&existing, &target.at, target.kind);
        let before = target
            .moved_from
            .as_ref()
            .and_then(|from| held_at(&existing, from, target.kind));
        let state = if let Some(held) = here.or(before) {
            let placed = placed(requests, held, target, rehearsing).await;
            let holds = fetchable.iter().find(|one| one.kind == target.kind);
            refiled(requests, held, target, holds, placed, rehearsing).await
        } else {
            let added = wire_one(
                requests.add_fulfilment_target(target),
                requests.fulfilment_targets(),
                |rows| held_at(rows, &target.at, target.kind).map(|have| have.id.clone()),
                Naming {
                    service: "requests",
                    resource: "fulfilment target",
                    noun: "request target",
                },
                journal,
                at,
                rehearsing.then(|| State::WouldWire {
                    yours: None,
                    ours: Some(reached_at(&target.at)),
                }),
            )
            .await;
            tested(requests, target, added).await
        };
        wirings.push(Wiring::settled(described_target(target), state));
    }
    wirings
}

/// A target the request service holds as `held`, left as it is where it is reached where
/// and with the key `target` names, and moved in place where it is not.
async fn placed(
    requests: &dyn Requests,
    held: &RegisteredTarget,
    target: &FulfilmentTarget,
    rehearsing: bool,
) -> State {
    if held.at == target.at && held.key == target.key {
        return State::AlreadyWired;
    }
    tested(
        requests,
        target,
        moved(requests, held, target, rehearsing).await,
    )
    .await
}

/// `written`, where it is a target just wired, held to the request service's own test
/// of it: a target is wired only once the service has reached the curator with it.
async fn tested(requests: &dyn Requests, target: &FulfilmentTarget, written: State) -> State {
    if written != State::Wired {
        return written;
    }
    match requests
        .test_fulfilment_target(target.kind, &target.at, &target.key)
        .await
    {
        Ok(()) => State::Wired,
        Err(failure) => State::Failed {
            detail: format!("the request service's own test of the target failed: {failure}"),
        },
    }
}

/// Move a target the request service holds to where, and with what, it should be
/// reached.
async fn moved(
    requests: &dyn Requests,
    held: &RegisteredTarget,
    target: &FulfilmentTarget,
    rehearsing: bool,
) -> State {
    if rehearsing {
        // Where only the key moves, the endpoint said twice would read as no change.
        return State::WouldWire {
            yours: (held.at != target.at).then(|| reached_at(&held.at)),
            ours: Some(reached_at(&target.at)),
        };
    }
    match requests
        .move_fulfilment_target(held, &target.at, &target.key)
        .await
    {
        Ok(()) => State::Wired,
        Err(failure) => unreached(&failure),
    }
}

/// Every quality profile and root folder the curator of one kind holds: what a request
/// target reaching it may fetch at and file into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetchable {
    /// The kind of video the curator fetches, which names the list its target is in.
    pub kind: Kind,
    /// The identifier of each quality profile it holds.
    pub profiles: Vec<u32>,
    /// Each root folder it holds.
    pub folders: Vec<String>,
}

/// `placed`, where the target held as `held` fetches at a quality profile and files into a
/// root folder its curator `holds`; otherwise with the one the curator does not hold
/// replaced with the one `target` names, the one a new registration is given.
///
/// A target whose placing failed, or a move only rehearsed, says that as it is; and a
/// request service that does not offer reading what a target fetches at leaves it as it
/// holds it.
async fn refiled(
    requests: &dyn Requests,
    held: &RegisteredTarget,
    target: &FulfilmentTarget,
    holds: Option<&Fetchable>,
    placed: State,
    rehearsing: bool,
) -> State {
    let Some(holds) = holds else {
        return placed;
    };
    if !matches!(placed, State::Wired | State::AlreadyWired) {
        return placed;
    }
    let filing = match requests.fulfilment_target_filing(held).await {
        Ok(filing) => filing,
        Err(Failure::Unsupported { .. }) => return placed,
        Err(failure) => return unreached(&failure),
    };
    let profile_held = holds.profiles.contains(&filing.profile.id);
    let folder_held = holds.folders.contains(&filing.folder);
    if profile_held && folder_held {
        return placed;
    }
    let wanted = TargetFiling {
        profile: if profile_held {
            filing.profile.clone()
        } else {
            target.profile.clone()
        },
        folder: if folder_held {
            filing.folder.clone()
        } else {
            target.folder.clone()
        },
    };
    if rehearsing {
        return State::WouldWire {
            yours: Some(fetching(&filing)),
            ours: Some(fetching(&wanted)),
        };
    }
    match requests.refile_fulfilment_target(held, &wanted).await {
        Ok(()) => State::Wired,
        Err(failure) => unreached(&failure),
    }
}

/// What a target fetches at and files into, as the report says it.
fn fetching(filing: &TargetFiling) -> String {
    format!("fetching at {} into {}", filing.profile.name, filing.folder)
}

/// The one the request service holds at `endpoint` in the list for `kind`,
/// if it holds one.
///
/// By where it is reached — never by name, so an operator who renamed it is not
/// handed a second copy of the same service.
fn held_at<'a>(
    held: &'a [RegisteredTarget],
    endpoint: &Endpoint,
    kind: Kind,
) -> Option<&'a RegisteredTarget> {
    held.iter()
        .find(|have| have.at == *endpoint && have.kind == kind)
}

/// Where a target is reached, as the report says it: the request gate by name, and
/// anything else by host and port.
pub(crate) fn reached_at(endpoint: &Endpoint) -> String {
    if endpoint.host == crate::app::gating::SERVICE {
        return "at the request gate".to_owned();
    }
    format!("at {}:{}", endpoint.host, endpoint.port)
}

/// A fulfilment target's description for the report.
pub(crate) fn described_target(target: &FulfilmentTarget) -> String {
    as_request_target(&target.name)
}

/// What a curator handed to the request service is called where it is reported.
pub(crate) fn as_request_target(name: &str) -> String {
    format!("{name} as a request target")
}

/// Wire the indexer's applications: register the media-filing curators it lacks, leave
/// the ones it already has, and record each write as a change.
///
/// The same shape as [`wire_root_folders`](super::wire_root_folders), matched by the address the indexer
/// reaches a curator on rather than by a label, so an application an operator
/// renamed is recognised as the same connection and not registered a second time.
/// An application already present is left exactly as it is and never rewritten,
/// which is what preserves an operator's own change to its sync settings.
pub async fn wire_applications(
    indexer: &dyn AppSync,
    service: &str,
    wanted: &[Application],
    journal: &mut Journal,
    at: Instant,
    rehearsing: bool,
) -> Vec<Wiring> {
    let existing = match observe_or_skip(indexer.applications().await, wanted, |application| {
        describe_application(service, application)
    }) {
        Ok(existing) => existing,
        Err(skipped) => return skipped,
    };

    let mut wirings = Vec::new();
    for application in wanted {
        let already = existing
            .iter()
            .find(|have| same_base_url(&have.base_url, &application.base_url));
        let state = if let Some(held) = already {
            current_key(indexer, held, application, rehearsing).await
        } else {
            wire_one(
                indexer.register_application(application),
                indexer.applications(),
                |rows| {
                    rows.iter()
                        .find(|have| same_base_url(&have.base_url, &application.base_url))
                        .map(|have| have.id.clone())
                },
                Naming {
                    service,
                    resource: "application",
                    noun: "application",
                },
                journal,
                at,
                rehearsing.then(|| State::WouldWire {
                    yours: None,
                    ours: Some(application.base_url.clone()),
                }),
            )
            .await
        };
        wirings.push(Wiring::settled(
            describe_application(service, application),
            state,
        ));
    }
    wirings
}

/// An application the indexer already holds, kept on the curator's current key.
///
/// The indexer shows a stored key only masked, so the only way to tell a key the curator
/// has since replaced is the indexer's own test, which runs with the key it stores. One
/// that fails is given the curator's current key, in place and nothing else, and tested
/// again. A rehearsal asks nothing: the test is a `POST`, which a rehearsal does not
/// send.
async fn current_key(
    indexer: &dyn AppSync,
    held: &RegisteredApplication,
    application: &Application,
    rehearsing: bool,
) -> State {
    if rehearsing || indexer.test_application(held).await.is_ok() {
        return State::AlreadyWired;
    }
    if let Err(failure) = indexer.rekey_application(held, &application.api_key).await {
        return unreached(&failure);
    }
    match indexer.test_application(held).await {
        Ok(()) => State::Wired,
        Err(failure) => unreached(&failure),
    }
}

/// An application connection's description for the report.
pub(super) fn describe_application(service: &str, application: &Application) -> String {
    format!("{} indexer sync via {service}", application.name)
}

/// Where a minted password is recorded before any service is given it, or why it could
/// not be: a service set to a password nothing recorded is one lemonfiber is locked out
/// of, so nothing here sets one this refused.
pub type Keep<'a> = &'a (dyn Fn(&str) -> Result<(), String> + Sync);

/// A connection whose minted password could not be recorded, and so was never set.
fn unkept(why: &str) -> State {
    let detail = format!(
        "the password lemonfiber generated could not be recorded, so it was not set: {why}"
    );
    State::Failed { detail }
}

/// What the runs before this one left of the media server administrator's password.
#[derive(Debug, Clone, Copy, Default)]
pub struct Left<'a> {
    /// The one recorded as in force: a media server was seen to take it.
    pub in_force: Option<&'a str>,
    /// One minted for a first run no media server was seen to finish with it.
    pub pending: Option<&'a str>,
}

/// Why a first run already done leaves the identity for a later run: whether the media
/// server took the password minted for it is not told yet.
const UNSETTLED: &str = "The media server is set up, and has not said yet whether it took the \
     administrator's password lemonfiber minted for it, which is kept; the next command asks it \
     again";

/// What the report calls the media server being the identity the request service signs
/// in against.
pub const IDENTITY: &str = "The media server as the request service's identity";

/// The first half of making the media server the identity source for the request
/// service: the media server's admin credential.
///
/// The media server has no key to read, so its admin password is one
/// lemonfiber mints, records through `keep`, and only then sets by driving the
/// first-run wizard; a wizard already run by the household leaves its password
/// unknown, so the wiring is skipped rather than reset. One recorded and then not
/// taken is what the next run gives the wizard it finds still waiting, recorded again
/// first, rather than one minted over it.
///
/// What `keep` records is never put in place of the password in force: that is done once
/// this answers with it, which is once the server took it.
///
/// Apart from the second half, [`wire_request_identity`], because what the request service
/// is pointed at may need this credential first: the request gate's media server key is
/// minted with it.
///
/// # Errors
///
/// The state the connection rests in where there is no credential to go on with.
pub async fn wire_media_server_admin(
    server: &dyn MediaServer,
    random: &dyn Random,
    left: Left<'_>,
    rehearsing: bool,
    keep: Keep<'_>,
) -> Result<String, State> {
    let completed = match server.startup_completed().await {
        Ok(done) => done,
        Err(failure) => return Err(unreached(&failure)),
    };
    if completed {
        return match (left.in_force, left.pending) {
            (Some(password), _) => Ok(password.to_owned()),
            (None, Some(_)) => Err(State::Skipped {
                reason: UNSETTLED.to_owned(),
            }),
            (None, None) => Err(State::Skipped {
                reason: "The media server was set up outside lemonfiber, so its admin password is unknown; a later run cannot complete this until it is set up through lemonfiber".to_owned(),
            }),
        };
    }
    // A wizard that has not run is an account a real pass would create, with a password
    // it would mint. Reported without minting one, for the reason the torrent client's
    // is: a value made up to describe a rehearsal has to go somewhere afterwards.
    if rehearsing {
        return Err(State::WouldWire {
            yours: None,
            ours: None,
        });
    }
    let Some(password) = left
        .pending
        .map(str::to_owned)
        .or_else(|| secret::generate(random))
    else {
        return Err(State::Failed {
            detail: crate::secret::NO_RANDOMNESS_FOR_PASSWORD.to_owned(),
        });
    };
    keep(&password).map_err(|why| unkept(&why))?;
    match server.create_admin(ADMIN, &password).await {
        Ok(()) => Ok(password),
        Err(failure) => Err(unreached(&failure)),
    }
}

/// The second half: the request service signed in through the media server at
/// `server_url`, spoken to in `protocol`, as the administrator with `password`, which on
/// a fresh request service also creates its owner, and its setup finished with what
/// `handing` makes. An already-initialised one is never re-pointed, since that would
/// cost the household its existing sign-ins.
pub async fn wire_request_identity(
    requests: &dyn Requests,
    protocol: Protocol,
    password: &str,
    server_url: &str,
    handing: &dyn Handing,
    rehearsing: bool,
) -> Wiring {
    let source = IdentitySource {
        at: server_url.to_owned(),
        protocol,
        credential: Some(Credential::UserPass {
            username: ADMIN.to_owned(),
            password: password.to_owned(),
        }),
        members_sign_in: true,
    };
    wire_request_source(requests, &source, handing, rehearsing).await
}

/// The request service signed in through the identity source `source`, which on a fresh
/// request service also creates its owner, and its setup finished with what `handing`
/// makes: the second half, for any credential or none.
pub async fn wire_request_source(
    requests: &dyn Requests,
    source: &IdentitySource,
    handing: &dyn Handing,
    rehearsing: bool,
) -> Wiring {
    let state = configure_requests(requests, source, handing, rehearsing).await;
    Wiring::settled(IDENTITY.to_owned(), state)
}

/// What a refused sign-in through `source` leaves the identity in: waiting, where `source`
/// carries no credential and its owner signs in themself, and unreached otherwise.
fn unestablished(failure: &Failure, source: &IdentitySource) -> State {
    match failure {
        Failure::Refused { detail, .. } if source.credential.is_none() => State::Skipped {
            reason: detail.clone(),
        },
        _ => unreached(failure),
    }
}

/// Point the request service at the media server, unless it is already initialised — which is
/// left untouched, whether lemonfiber initialised it on an earlier run or the
/// household set it up with accounts of its own. A fresh request service is signed in,
/// its setup finished with the credential `handing` makes for it then, and read back: it
/// must report itself initialised, or the write did not land. A source carrying no
/// credential is one whose owner signs in themself, so its refusal is that sign-in not
/// made yet, which the run waits on rather than fails over.
async fn configure_requests(
    requests: &dyn Requests,
    source: &IdentitySource,
    handing: &dyn Handing,
    rehearsing: bool,
) -> State {
    if !rehearsing {
        if let Err(failure) = requests.establish(source).await {
            return unestablished(&failure, source);
        }
    }
    let initialized = match requests.initialized().await {
        Ok(done) => done,
        Err(failure) => return unreached(&failure),
    };
    if initialized {
        return State::AlreadyWired;
    }
    // Below the read, because a service already initialised is left untouched on a real
    // run too — so a rehearsal of that is the run, and only the fresh one has anything
    // to report.
    if rehearsing {
        return State::WouldWire {
            yours: None,
            ours: Some(source.at.clone()),
        };
    }
    let credential = match handing.made().await {
        Ok(credential) => credential,
        Err(state) => return state,
    };
    let finishing = IdentitySource {
        credential,
        ..source.clone()
    };
    let configured = requests.configure_identity(&finishing).await;
    let kept = handing.kept(configured.is_ok()).await;
    if let Err(failure) = configured {
        return unreached(&failure);
    }
    if let Err(state) = kept {
        return state;
    }
    match requests.initialized().await {
        Ok(true) => State::Wired,
        Ok(false) => State::Failed {
            detail:
                "the request service accepted the sign-in but did not report itself initialised"
                    .to_owned(),
        },
        Err(failure) => unreached(&failure),
    }
}

#[cfg(test)]
mod tests;
