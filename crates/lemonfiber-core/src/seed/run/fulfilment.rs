//! The curators the request service hands a request to.
//!
//! The request service does not discover them. Until it is told, a household member
//! asks for something, the ask is accepted, and no downloader ever hears about it.
//!
//! Only the curators actually in the stack are offered, which is the half that decides
//! what the household may ask for at all: the request service offers what its
//! targets can deliver, so television is not offered where no curator files it.
//!
//! Two of the four curators are request targets. The request service fetches film and
//! television and nothing else, so the ones filing music and books are not targets —
//! not an omission, but the same rule applied: a curator that cannot fulfil a request
//! is not offered as somewhere to send one.

use lemonfiber_manifest::Service;

use super::connecting::{pairings, Cleared, Connection};
use super::Ctx;
use crate::ports::media::Kind;
use crate::ports::service::{
    Client as _, Endpoint, FulfilmentTarget, QualityProfile, RegisteredFolder, RegisteredTarget,
    Requests,
};
use crate::seed::{Fetchable, State, Wiring};
use crate::wiring::{Address, Filler, Fillers};

/// One curator the request service hands requests to: which it is, the service the
/// request gate asks it through, and whether it fetches television rather than film.
pub(super) struct Fulfils<'a> {
    /// The curator.
    pub(super) filler: &'a Filler,
    /// The service speaking `library.curate` for it, which the request gate asks.
    pub(super) adapter: &'a Filler,
    /// Where the request gate reaches that service beside the others.
    pub(super) at: &'a Address,
    /// The kind of video it fetches.
    pub(super) kind: Kind,
    /// The request service the gate cleared it for.
    pub(super) asker: Cleared<'a>,
}

/// Every curator the request service asks for and lemonfiber hands it, as the stack's
/// asks settle them — the one answer the request service's targets, the request gate's
/// routes and the credentials taken back from the request service all read.
pub(super) fn fulfilling(fillers: &Fillers) -> Vec<Fulfils<'_>> {
    pairings(fillers)
        .into_iter()
        .filter_map(|pairing| match pairing.made {
            Ok((Connection::Fulfilment { kind }, at, asker)) => Some(Fulfils {
                filler: pairing.filler,
                adapter: super::connecting::curators_adapter(fillers, pairing.filler)?,
                at,
                kind,
                asker,
            }),
            _ => None,
        })
        .collect()
}

/// Every curator the request service should hand requests to, each at the request gate's
/// route for the kind of video it fetches.
///
/// Each is read rather than assumed: the profile it fetches at and the folder it
/// files into are asked of the curator itself over `library.curate`, through the adapter
/// in front of it, because the request service must name both when it hands over a
/// request, and an operator may have renamed or replaced what setup created.
///
/// A curator that cannot answer, that this machine cannot reach, or that has no profile
/// or folder to name, is left out rather than registered half-configured — a target the
/// request service holds but cannot fetch through is worse than one it does not hold,
/// because the request is accepted either way and only the second is visibly missing.
///
/// What each curator holds beside them is read in the same pass, so a target the request
/// service already holds keeps a profile and folder the curator holds and has one it does
/// not replaced.
async fn wanted_targets(
    ctx: &Ctx,
    fillers: &Fillers,
    curators: &[Fulfils<'_>],
    held: &[RegisteredTarget],
) -> (Vec<FulfilmentTarget>, Vec<Fetchable>) {
    let mut wanted = Vec::new();
    let mut fetchable = Vec::new();
    for fulfils in curators {
        let filler = fulfils.filler;
        let Some(client) = super::curating::curated(ctx, fillers, filler).await else {
            continue;
        };
        let (Ok(profiles), Ok(folders)) =
            (client.quality_profiles().await, client.root_folders().await)
        else {
            continue;
        };
        let (Some(profile), Some(folder)) = (first_profile(&profiles), first_folder(&folders))
        else {
            continue;
        };
        fetchable.push(Fetchable {
            kind: fulfils.kind,
            profiles: profiles.iter().map(|one| one.id).collect(),
            folders: folders.into_iter().map(|one| one.path).collect(),
        });
        wanted.push(FulfilmentTarget {
            name: filler.name.clone(),
            at: super::tokens::through_the_gate(super::tokens::route_of(fulfils.kind)),
            moved_from: from_before(filler, fulfils.kind, held),
            key: String::new(),
            kind: fulfils.kind,
            profile,
            folder,
        });
    }
    (wanted, fetchable)
}

/// Where the request service holds `filler` from before it reached it at the route for its
/// media: at the gate's route under its id, or at its own address, holding its own key.
fn from_before(filler: &Filler, kind: Kind, held: &[RegisteredTarget]) -> Option<Endpoint> {
    let own = filler.address.as_ref().map(|at| Endpoint {
        host: at.host.clone(),
        port: at.port,
        base: String::new(),
    });
    [Some(super::tokens::through_the_gate(&filler.id)), own]
        .into_iter()
        .flatten()
        .find(|before| held.iter().any(|one| one.at == *before && one.kind == kind))
}

/// The profile requests are fetched at.
///
/// The first the curator reports, which is what setup wired: a stack with several is
/// one the operator has arranged themselves, and the request service takes one
/// default rather than choosing between them.
fn first_profile(profiles: &[QualityProfile]) -> Option<QualityProfile> {
    profiles.first().cloned()
}

/// Where what it fetches is filed — the first folder it reports, for the same reason.
fn first_folder(folders: &[RegisteredFolder]) -> Option<String> {
    folders.first().map(|folder| folder.path.clone())
}

/// Hand the request service every curator this stack has that can fulfil a request.
///
/// Nothing to do where the stack has no request service: there is nobody to tell.
pub(super) async fn seed_fulfilment_targets(
    ctx: &Ctx,
    services: &[Service],
    fillers: &Fillers,
) -> Vec<Wiring> {
    let mut wirings = Vec::new();
    for (asker, curators) in by_asker(fulfilling(fillers)) {
        wirings.extend(handed(ctx, services, fillers, asker, &curators).await);
    }
    wirings
}

/// Every curator, grouped under the request service the gate cleared it for.
fn by_asker(curators: Vec<Fulfils<'_>>) -> Vec<(Cleared<'_>, Vec<Fulfils<'_>>)> {
    let mut found: Vec<(Cleared<'_>, Vec<Fulfils<'_>>)> = Vec::new();
    for fulfils in curators {
        match found
            .iter_mut()
            .find(|(asker, _)| asker.id == fulfils.asker.id)
        {
            Some((_, held)) => held.push(fulfils),
            None => found.push((fulfils.asker, vec![fulfils])),
        }
    }
    found
}

/// Hand one request service the curators the gate cleared for it.
async fn handed(
    ctx: &Ctx,
    services: &[Service],
    fillers: &Fillers,
    asker: Cleared<'_>,
    curators: &[Fulfils<'_>],
) -> Vec<Wiring> {
    let Some(requests) = crate::app::targets::requests_as_owner(ctx, asker.answering()).await
    else {
        return Vec::new();
    };
    if crate::app::gating::service(services).is_none() {
        return curators
            .iter()
            .map(|fulfils| {
                Wiring::settled(
                    format!("{} into {}", fulfils.filler.name, asker.name),
                    State::Unmatched {
                        reason: UNGATED.to_owned(),
                    },
                )
            })
            .collect();
    }
    let held = requests.fulfilment_targets().await.unwrap_or_default();
    let (wanted, fetchable) = wanted_targets(ctx, fillers, curators, &held).await;
    if wanted.is_empty() {
        return Vec::new();
    }
    Box::pin(through_the_gate(
        ctx,
        fillers,
        requests.as_ref(),
        wanted,
        &fetchable,
        &held,
    ))
    .await
}

/// Why a curator is handed to no request service in a stack without the request gate.
const UNGATED: &str = "the request service reaches a curator only through the request gate, \
                       and the stack runs none, so nothing the household asks for is sent on \
                       to it";

/// Hand the request service `wanted` as they are, each fetching at what its curator holds
/// as `fetchable` says.
async fn wired(
    ctx: &Ctx,
    requests: &dyn Requests,
    wanted: &[FulfilmentTarget],
    fetchable: &[Fetchable],
) -> Vec<Wiring> {
    let mut journal = crate::journal::Journal::new();
    crate::seed::wire_fulfilment_targets(
        requests,
        wanted,
        fetchable,
        &mut journal,
        ctx.stamp(),
        ctx.dry_run,
    )
    .await
}

/// Hand the request service `wanted` at the request gate, each under a token of its
/// route that the gate accepts.
async fn through_the_gate(
    ctx: &Ctx,
    fillers: &Fillers,
    requests: &dyn Requests,
    wanted: Vec<FulfilmentTarget>,
    fetchable: &[Fetchable],
    held: &[RegisteredTarget],
) -> Vec<Wiring> {
    let Some(kept) = super::tokens::Kept::read(ctx, fillers).await else {
        return wanted
            .iter()
            .map(|target| {
                Wiring::settled(
                    crate::seed::described_target(target),
                    State::Failed {
                        detail: super::tokens::UNASKED.to_owned(),
                    },
                )
            })
            .collect();
    };
    let (gated, mut wirings) = kept.targets(ctx, wanted, held);
    if ctx.dry_run {
        wirings.extend(wired(ctx, requests, &gated, fetchable).await);
        return wirings;
    }
    let presented: Vec<super::tokens::Presented> =
        gated.iter().map(super::tokens::Presented::by).collect();
    let beside = match kept.beside(&presented).await {
        Ok(beside) => beside,
        Err(reason) => {
            let detail = super::tokens::Kept::unwritten(&reason);
            wirings.extend(gated.iter().map(|target| {
                Wiring::settled(
                    crate::seed::described_target(target),
                    State::Failed {
                        detail: detail.clone(),
                    },
                )
            }));
            return wirings;
        }
    };
    let told = wired(ctx, requests, &gated, fetchable).await;
    let holding: Vec<bool> = told
        .iter()
        .map(|wiring| matches!(wiring.state, State::Wired | State::AlreadyWired))
        .collect();
    wirings.extend(told);
    // The old tokens stay accepted beside the new where this cannot be written, which
    // keeps every call working and is said rather than called done.
    if let Err(reason) = kept.only(&beside, &presented, &holding).await {
        wirings.push(Wiring::settled(
            TOKENS.to_owned(),
            State::Failed {
                detail: super::tokens::Kept::unwritten(&reason),
            },
        ));
    }
    wirings
}

/// What the report calls the gate's tokens, where retiring the old ones fails.
const TOKENS: &str = "The request gate's tokens";
