//! Telling the request service who is in the household, and holding whoever is narrowed to
//! what they may watch.

use super::standing::Held;
use crate::app::Ctx;
use crate::model::Linked;
use crate::ports::service::Member;

/// Hold what this person may ask for to the same decision as what they may watch.
///
/// **This is the hole the setting exists to close.** A limit on the media server decides
/// what an account is offered; it says nothing at all about what that account may ask
/// the request service to fetch, and a child who cannot watch something but can pull it
/// into the library has been given half a limit. The request service has no notion of a
/// content rating, so what it can be told instead is the difference that matters: what
/// this person asks for waits for somebody to see it.
///
/// Reached with the service already signed in, because telling it about the household
/// and holding one of them are one errand: see [`told`].
async fn holding(access: &crate::app::targets::HouseholdAccess, member: &str) -> Linked {
    match access.requests.requesting(member).await {
        // Nothing to hold rather than a failure to hold something: a member this
        // service has never heard of has no second permission to disagree with the
        // first, and the next run makes the account and holds it then.
        Ok(None) => Linked::NotTried,
        Ok(Some(requesting)) if !requesting.approves_own => Linked::Made,
        Ok(Some(requesting)) => match access.requests.approval_first(&requesting.id).await {
            Ok(()) => Linked::Made,
            Err(_) => Linked::NotYet,
        },
        Err(_) => Linked::NotYet,
    }
}

/// Whether the request service would hold the one being narrowed, said by a rehearsal
/// before anything is written.
///
/// `Made` where a request service is wired and can be asked, as the run would ask it;
/// `NotTried` where there is none, or nobody is being narrowed. Nothing is sent to the
/// service: reaching it is a read of the stack and its key.
pub(super) async fn would_hold(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    allowed: Option<&crate::ports::service::Allowed>,
) -> Linked {
    if allowed.is_none() {
        return Linked::NotTried;
    }
    match crate::app::targets::household_requests(ctx, manifest).await {
        Some(_) => Linked::Made,
        None => Linked::NotTried,
    }
}

/// Everybody the media server holds now, as the identifiers the request service reads.
///
/// **Everybody, not only the person just invited.** The request service skips anybody
/// it already holds, so sending the whole household is what completes a link an earlier
/// run could not make — and it completes it without anything having been written down
/// in between, which is the only kind of "later" that survives this program being
/// closed, reinstalled, or run from somewhere else.
///
/// The invitations just removed are left out: they no longer have an account.
pub(super) fn to_link(held: &Held, made: &Member) -> Vec<String> {
    let mut linking: Vec<String> = held
        .household
        .iter()
        .flatten()
        .filter(|member| {
            !held
                .spent
                .withdrawn
                .iter()
                .any(|gone| gone.member.id == member.id)
        })
        .map(|member| member.id.clone())
        .collect();
    // The account just made was not in the household when it was read.
    if !linking.contains(&made.id) {
        linking.push(made.id.clone());
    }
    linking
}

/// What the request service was told, in the two things there are to tell it.
pub(super) struct Told {
    /// Whether it holds an account for everybody the media server does.
    pub(super) linked: Linked,
    /// Whether what the one being narrowed asks for was held to the same decision.
    pub(super) requesting: Linked,
}

/// Tell the request service about them, and hold the narrowed one to what they may
/// watch — where there is a service and it can be reached.
///
/// **One errand rather than two**, because it is one sign-in and one set of reasons it
/// could not be made: a second reach would be a second chance to disagree about whether
/// the service answered at all.
///
/// **Best-effort by design.** The account on the media server is what an invitation
/// *is*, and it stands whether or not a second service is up — so a request service
/// that will not answer is reported rather than allowed to refuse the invitation. What
/// the person cannot do yet is worth a line; it is not worth the account.
pub(super) async fn told(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    members: &[String],
    narrowed: Option<&str>,
) -> Told {
    let Some(access) = crate::app::targets::household_requests(ctx, manifest).await else {
        return Told {
            linked: Linked::NotTried,
            requesting: Linked::NotTried,
        };
    };
    if access.requests.answers().await.is_err() {
        return Told {
            linked: Linked::NotYet,
            requesting: Linked::NotYet,
        };
    }
    let linked = if access.requests.link_members(members).await.is_err() {
        Linked::NotYet
    } else {
        Linked::Made
    };
    // After the link, because there has to be an account over there to hold.
    let requesting = match narrowed {
        None => Linked::NotTried,
        Some(member) => holding(&access, member).await,
    };
    if linked == Linked::Made {
        crate::household::run::once_linked(ctx, access.requests.as_ref(), members).await;
    }
    Told { linked, requesting }
}
