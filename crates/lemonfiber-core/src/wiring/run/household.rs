//! What a choice of the media server or the request service means for the household: whether
//! it can still sign in to ask for something, and what each member leaves behind.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::{identity::source, request::intake};
use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::error::{Diagnose, Problem};
use crate::model::{MemberRequests, RequestsLeft};
use crate::plugin::Installed;
use crate::ports::service::{HouseholdRequest, RequestStatus};
use crate::wiring::{settle, signing_in, Chosen, Fillers, Substitution, Unfilled, Wired};

/// What a choice means for the household.
#[derive(Default)]
pub(super) struct Bearing {
    /// The requests that stay behind, where it moves to another media server.
    pub(super) requests_left: Option<RequestsLeft>,
    /// The request service that does not say whether the household can sign in after it.
    pub(super) sign_in_unknown: Option<String>,
}

/// The request service's ask no media server it signs the household in through fills, among
/// `wired`, where the household uses that request service.
///
/// # Errors
///
/// The [`Problem`] for a stack or a record of what is installed that cannot be read.
pub(super) async fn unsigned(ctx: &Ctx, wired: &[Wired]) -> Result<Option<Unfilled>, Box<Problem>> {
    let installed = crate::app::plugins::read(ctx)?;
    let Some(parted) = signing_in::parted(installed.installed(), wired, None) else {
        return Ok(None);
    };
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    let running = crate::app::engine::active(ctx, &manifest).await;
    Ok(signing_in::in_use(installed.installed(), wired, &running).then_some(parted))
}

/// What `substitution`, made over what `chosen` holds, means for the household. Where the
/// household does not use the request service, `substitution` no longer says that nobody can
/// sign in to it.
pub(super) async fn bearing(
    ctx: &Ctx,
    (manifest, installed): (&Manifest, &[Installed]),
    chosen: &Chosen,
    substitution: &mut Substitution,
) -> Bearing {
    let bears = [source::CAPABILITY, intake::CAPABILITY];
    if !bears.contains(&substitution.capability.as_str()) {
        return Bearing::default();
    }
    let after = settle(manifest, installed, &chosen.recorded(&substitution.setting));
    let running = crate::app::engine::active(ctx, manifest).await;
    if !signing_in::in_use(installed, &after, &running) {
        substitution
            .leaves_unfilled
            .retain(|one| one.instead.is_none());
        return Bearing::default();
    }
    let parts = substitution
        .leaves_unfilled
        .iter()
        .any(|one| one.instead.is_some());
    let moves =
        !parts && substitution.capability == source::CAPABILITY && substitution.was.is_some();
    Bearing {
        requests_left: if moves {
            left(ctx, manifest, installed, chosen).await
        } else {
            None
        },
        sign_in_unknown: signing_in::unknown(installed, &after),
    }
}

/// The requests each member leaves behind in the request service filling `request.intake` as
/// `chosen` stands; nothing where none does.
async fn left(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
) -> Option<RequestsLeft> {
    let project = crate::app::project::directory(ctx);
    let fillers = Fillers::of(manifest, installed, chosen, project.as_deref());
    let (filler, _) = fillers.filling(intake::CAPABILITY)?;
    let asked = match crate::app::targets::requests_as_owner(ctx, filler).await {
        Some(requests) => requests.requests().await.ok(),
        None => None,
    };
    Some(RequestsLeft {
        members: asked.as_deref().map(counted),
    })
}

/// How many of `requests` each member leaves behind: those already decided, by the account
/// that asked, and none of the owner's, whose account comes along as it is.
fn counted(requests: &[HouseholdRequest]) -> Vec<MemberRequests> {
    let mut held: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for one in requests.iter().filter(|one| {
        one.request_status != Some(RequestStatus::Pending)
            && one.member != crate::config::MEDIA_SERVER_ADMIN_USER
    }) {
        let account = one.member_id.as_deref().unwrap_or_default();
        *held.entry((&one.member, account)).or_default() += 1;
    }
    held.into_iter()
        .map(|((member, _), requests)| MemberRequests {
            member: member.to_owned(),
            requests,
        })
        .collect()
}

#[cfg(test)]
mod tests;
