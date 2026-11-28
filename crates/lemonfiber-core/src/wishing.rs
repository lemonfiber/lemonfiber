//! A member looking for a title the house does not hold yet, and asking for it.
//!
//! **Every title comes through the core, under the member's own limits.** Whatever
//! fills `request.intake` is asked, over the contract where it speaks it and through
//! this build's adapter otherwise, and nothing else is. A title outside the member's
//! limits is left out of a search, never shown as unavailable, and an ask naming one is
//! answered as no such title, so asking reveals nothing a search hides.
//!
//! **Only kinds the house can fetch now are offered.** The core decides from the curators
//! running, and says which in its answer; the member chooses no kind.
//!
//! **Every refusal is said to the household.** Each carries a sentence and a remedy written
//! for whoever is asking, naming no service, size, address or state of the stack; a fault
//! of the stack reads as asking not working right now, with whoever runs the house told.

mod ask;
mod beside;
mod collect;
mod cover;
pub(crate) mod fault;
mod find;
mod found;
mod kinds;
mod place;
mod poster;

use std::collections::BTreeSet;
use std::sync::Arc;

use lemonfiber_contract::capabilities::request::intake;

use crate::app::targets::{fillers_here, identity, request_service, requests_as_owner, IDENTITY};
use crate::app::{Ctx, Outcome, Wishing};
use crate::error::codes::wish::{
    ALREADY_HERE, CANNOT_FETCH, NOBODY_ASKING, NOTHING_LEFT, NOT_ASKABLE, NOT_A_MEMBER,
    NOT_A_PLACE, NOT_A_SEARCH, NOT_CHECKED, NOT_ITS_SEASON, NOT_SET_UP, NOT_WORKING, NO_PICTURE,
    NO_ROOM,
};
use crate::error::{Code, Problem, Remedy, State};
use crate::ports::docker::Lifecycle;
use crate::ports::media::Kind;
use crate::ports::service::{Detail, Member};
use crate::wiring::Fillers;
use fault::{not_working, Cause};

use crate::rating::Limits;
use find::searched;

pub(crate) use beside::settled as settled_beside;
pub(crate) use cover::{cover, kept_cover};
pub(crate) use poster::poster;

/// Every refusal a member's search, ask or poster answers with, which a client names by
/// its code.
pub const REFUSALS: [Code; 14] = [
    NOT_A_SEARCH,
    NOT_A_PLACE,
    NOT_ASKABLE,
    CANNOT_FETCH,
    ALREADY_HERE,
    NOTHING_LEFT,
    NO_ROOM,
    NOT_WORKING,
    NOT_SET_UP,
    NOT_ITS_SEASON,
    NOBODY_ASKING,
    NOT_A_MEMBER,
    NO_PICTURE,
    NOT_CHECKED,
];

/// What a member's search or ask comes to.
///
/// # Errors
///
/// The [`Problem`] the request is refused with, in the household's words.
pub(crate) async fn wished(ctx: &Ctx, wishing: Wishing) -> Result<Outcome, Box<Problem>> {
    match wishing {
        Wishing::Find {
            member,
            term,
            after,
            unit: None,
        } => find::found(ctx, &member, &term, after.as_deref())
            .await
            .map(Outcome::Askable),
        Wishing::Find {
            member,
            term,
            after,
            unit: Some(unit),
        } => collect::found(ctx, &member, &term, after.as_deref(), unit)
            .await
            .map(Outcome::Askable),
        Wishing::Kinds { member } => kinds::kinds(ctx, &member).await.map(Outcome::AskableKinds),
        Wishing::Ask {
            member,
            wish,
            found,
        } => ask::asked(ctx, &member, wish, found.as_deref())
            .await
            .map(Outcome::Asked),
        Wishing::Collect {
            member,
            unit,
            reference,
            found,
        } => collect::asked(ctx, &member, unit, &reference, found.as_deref())
            .await
            .map(Outcome::Asked),
    }
}

/// What the member `reached` names may ask for, each request filed for them as the request
/// service's owner counted as theirs.
///
/// # Errors
///
/// The failure of whichever question the request service did not answer.
async fn allowance(
    ctx: &Ctx,
    reached: &Reached,
) -> Result<crate::household::run::OwnAllowance, crate::ports::service::Failure> {
    crate::household::run::allowance_of(
        reached.requests.as_ref(),
        &reached.member,
        ctx.stamp(),
        &crate::household::run::as_owner::kept(ctx),
    )
    .await
}

/// Everything one member's search or ask is answered from.
struct Reached {
    /// Whatever fills `request.intake`, asked as its owner.
    requests: Arc<dyn intake::Fills>,
    /// The member, as the media server holds their account.
    member: Member,
    /// What the member may watch, and so may be offered.
    limits: Limits,
    /// The kinds the house can fetch now.
    kinds: Vec<Kind>,
    /// Where asks filed or kept as the request service's owner are kept.
    kept: std::path::PathBuf,
}

/// The member `named`, their limits, the kinds the house can fetch and the service that
/// answers for titles beyond the house.
///
/// # Errors
///
/// A [`Problem`] where nobody is named, where the house has no request service or media
/// server, where either cannot be asked, where nobody in the household goes by `named`,
/// and where the member is held to a limit that cannot be read.
async fn reached(ctx: &Ctx, named: &str) -> Result<Reached, Box<Problem>> {
    if named.trim().is_empty() {
        return Err(refused(NOBODY_ASKING, "Nobody was named."));
    }
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|_| not_working(ctx, Cause::StackUnread))?;
    let fillers = fillers_here(ctx, &manifest);
    let (Some(filler), Some(_)) = (request_service(&fillers), fillers.filling(IDENTITY)) else {
        return Err(refused(
            NOT_SET_UP,
            "This house isn't set up for asking for new things.",
        ));
    };
    let kept = crate::app::targets::beside_env(ctx, crate::config::paths::ASKED_AS_OWNER)
        .ok_or_else(|| not_working(ctx, Cause::KeptNowhere))?;
    let requests = requests_as_owner(ctx, filler)
        .await
        .ok_or_else(|| not_working(ctx, Cause::RequestsUnreached))?;
    let server = identity(ctx, &manifest)
        .await
        .ok_or_else(|| not_working(ctx, Cause::ServerUnreached))?;
    let accounts = server
        .household()
        .await
        .map_err(|_| not_working(ctx, Cause::HouseholdUnread))?;
    let member = crate::app::held::account(&accounts, named)
        .cloned()
        .ok_or_else(|| refused(NOT_A_MEMBER, "Nobody in this household is known by that."))?;
    let limits = Limits::of(server.as_ref(), &member.access)
        .await
        .ok_or_else(|| not_working(ctx, Cause::LimitsUnread))?;
    Ok(Reached {
        requests,
        member,
        limits,
        kinds: deliverable(ctx, &fillers).await,
        kept,
    })
}

/// The kinds of title a curator that is running now files, television first.
///
/// Nothing where the engine cannot say what is running: a kind nobody can be shown to
/// fetch is not offered.
async fn deliverable(ctx: &Ctx, fillers: &Fillers) -> Vec<Kind> {
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return Vec::new();
    };
    let running: BTreeSet<&str> = containers
        .iter()
        .filter(|container| container.lifecycle == Lifecycle::Running)
        .map(|container| container.service.as_str())
        .collect();
    let curators = crate::seed::run::curators(fillers);
    Kind::ALL
        .into_iter()
        .filter(|kind| {
            curators.iter().any(|curator| {
                running.contains(curator.id())
                    && curator
                        .media_types()
                        .iter()
                        .any(|media| media == kind.media_type())
            })
        })
        .collect()
}

/// What the title `id` of `kind` is, where it is one `reached` may ask for, looked up
/// again before it is called unknown where the member's own search `vouched` for it.
///
/// A title outside the member's limits and one the service does not know get the same
/// answer, so nothing reveals a title a search hides.
///
/// # Errors
///
/// The refusal for a kind this house cannot fetch, for a title it may not ask for, for one
/// vouched for that could not be looked up again, and for a service that does not answer.
async fn titled(
    ctx: &Ctx,
    reached: &Reached,
    kind: Kind,
    id: &str,
    vouched: bool,
) -> Result<Detail, Box<Problem>> {
    if !reached.kinds.contains(&kind) {
        return Err(refused(
            CANNOT_FETCH,
            &format!("This house can't fetch {} right now.", plural_noun(kind)),
        ));
    }
    if id.trim().is_empty() {
        return Err(no_such_title());
    }
    let region = reached.limits.region();
    let detail = found::looked_up(
        vouched,
        reached.requests.detail(kind, id, region).await,
        || reached.requests.detail(kind, id, region),
    )
    .await
    .map_err(|refused| refused.unwrap_or_else(|| not_working(ctx, Cause::LookupUnanswered)))?;
    if reached.limits.restricted() && !reached.limits.admits(detail.certification.as_deref()) {
        return Err(no_such_title());
    }
    Ok(detail)
}

/// The refusal for a title the member may not ask for, whether nobody knows it or it is
/// outside their limits.
fn no_such_title() -> Box<Problem> {
    refused(NOT_ASKABLE, "There's no such title to ask for.")
}

/// What a household calls titles of `kind`, many of them.
const fn plural_noun(kind: Kind) -> &'static str {
    match kind {
        Kind::Movies => "films",
        Kind::Tv => "series",
    }
}

/// A refusal under `code`, said to the household, with the registry's remedy.
fn refused(code: Code, summary: &str) -> Box<Problem> {
    let remedy = code.declaration().map_or("", |declared| declared.remedy());
    refused_with(code, summary, remedy)
}

/// A refusal under `code`, said to the household, with `remedy`.
fn refused_with(code: Code, summary: &str, remedy: &str) -> Box<Problem> {
    let meaning = code.declaration().map_or("", |declared| declared.meaning());
    Box::new(Problem::new(code, summary, meaning, Remedy::new(remedy)).in_state(State::Guided))
}

/// What a member is told where the house has no room for anything new, told as the
/// house's and never as their own limit.
const NO_ROOM_SAID: &str = "The house has no room for new things right now.";

/// The refusal for an ask the house has no room for.
fn no_room() -> Box<Problem> {
    refused(NO_ROOM, NO_ROOM_SAID)
}

/// `text` begun with a capital letter.
fn capitalised(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests;
