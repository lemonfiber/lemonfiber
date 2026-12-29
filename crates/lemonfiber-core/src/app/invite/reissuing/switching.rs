//! Keeping a lost device out where its person could not be given a new way in.
//!
//! Leaving everything as it was is right for an ordinary reset and wrong for this one: somebody
//! else may hold the device. So the account is switched off at once, and the same command
//! finishes the rest once what was in the way is put right.

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;

use super::refusals::{still_on, switched_off};
use super::signed_out;
use crate::app::invite::offering;
use crate::app::Ctx;
use crate::error::{Problem, Remedy};
use crate::model::SignedOutOf;
use crate::ports::service::Member;

/// Switch `member` off because no new way in could be made for them, `why` being what was in
/// the way, and say so.
///
/// An offer still on record for them goes with it, so the service that answers invitations is
/// never handed it again. Everybody is signed out of the request service as was agreed to: a
/// device signed in there stays so when the account is switched off.
pub(super) async fn off(
    ctx: &Ctx,
    server: &dyn source::Fills,
    manifest: &Manifest,
    member: &Member,
    why: Problem,
) -> Problem {
    if server.suspend(&member.id).await.is_err() {
        return still_on(&member.name, why);
    }
    offering::as_it_was(ctx, member, None);
    crate::screening::leaving(ctx, manifest, &member.id).await;
    crate::screening::grants::forgotten(ctx, &member.id);
    let requests = signed_out(ctx, manifest, true)
        .await
        .into_iter()
        .find(|one| one.place == SignedOutOf::RequestService)
        .map(|one| one.said);
    switched_off(&member.name, why, requests)
}

/// `why` nothing would be reset, said before it is agreed to, with what agreeing does all the
/// same.
pub(super) fn would(name: &str, why: Problem) -> Problem {
    why.or_try(
        Remedy::new(
            "To keep the lost device out until then, run this now: it switches the account off",
        )
        .with_detail(super::refusals::again(name)),
    )
}
