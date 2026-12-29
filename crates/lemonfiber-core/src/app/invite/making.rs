//! Making the account somebody is invited to, or none of it.

use lemonfiber_contract::capabilities::identity::source;

use super::declining::{self, Page};
use super::handing::{self, Drawn};
use super::joining::Secret;
use super::offering;
use super::standing::Held;
use crate::app::Ctx;
use crate::ports::service::{Allowed, Member};

/// Make the account, holding what was `drawn` for it, and date and ready it — or none of it.
///
/// **An account that fails any of it is taken back.** All of it is part of what the offer
/// promises: a window, a link that opens it, and an account narrowed as the operator chose and
/// bounded against a stranger guessing at it.
///
/// That it is being made is written down before the call that makes it. Where the answer to
/// that call never comes, the account may be there all the same, and what is written down is
/// what has the next reading of the household find it.
pub(super) async fn made(
    ctx: &Ctx,
    server: &dyn source::Fills,
    held: &Held,
    name: &str,
    allowed: Option<&Allowed>,
    (page, drawn): (&Page, &Drawn),
) -> Result<(Member, Secret), Box<crate::error::Problem>> {
    offering::making(ctx, name, true)?;
    let member = match server.invite(name, Some(drawn.password())).await {
        Ok(member) => member,
        Err(failure) => {
            let refusal = crate::error::Diagnose::problem(&failure);
            return Err(Box::new(unanswered(ctx, server, name, refusal).await));
        }
    };
    match readied(ctx, server, held, &member, allowed, (page, drawn)).await {
        Ok(secret) => Ok((member, secret)),
        Err(refusal) => Err(Box::new(undone(server, &member, *refusal).await)),
    }
}

/// The offer on the account just made, dated, readied and handed to the service that answers
/// it, with the secret that opens it.
async fn readied(
    ctx: &Ctx,
    server: &dyn source::Fills,
    held: &Held,
    member: &Member,
    allowed: Option<&Allowed>,
    (page, drawn): (&Page, &Drawn),
) -> Result<Secret, Box<crate::error::Problem>> {
    let began = offering::begun(ctx, held, member)
        .ok_or_else(|| Box::new(offering::unrecorded(&member.name)))?;
    offering::guarded(server, member, allowed, true).await?;
    let secret = handing::finished(ctx, server, member, began, drawn).await?;
    declining::handed_over(ctx, server, page, member)
        .await
        .ok_or_else(|| Box::new(declining::not_handed_over(&member.name)))?;
    Ok(secret)
}

/// What is said where the media server did not say that it made an account called `name`: the
/// refusal, once the account is looked for and taken back where it was made all the same.
///
/// Where that cannot be told, what was written down stays, and the refusal says so.
async fn unanswered(
    ctx: &Ctx,
    server: &dyn source::Fills,
    name: &str,
    refusal: crate::error::Problem,
) -> crate::error::Problem {
    let asked = name.to_lowercase();
    let found = server.household().await.map(|household| {
        household
            .into_iter()
            .find(|member| member.name.to_lowercase() == asked)
    });
    let gone = match found {
        Ok(None) => true,
        Ok(Some(member)) => server.withdraw(&member.id).await.is_ok(),
        Err(_) => false,
    };
    if gone && offering::making(ctx, name, false).is_ok() {
        return refusal;
    }
    refusal.or_try(crate::error::Remedy::new(format!(
        "An account called {name} may have been made all the same. Its password was told to \
         nobody, so nobody gets in with it. Invite {name} again, or remove it in the media \
         server's own settings"
    )))
}

/// Take back an account a refused offer made, saying so on the refusal.
///
/// Where the media server will not take it back either, the refusal says which account
/// was left and what it is, because that is now the operator's to remove.
async fn undone(
    server: &dyn source::Fills,
    member: &Member,
    refusal: crate::error::Problem,
) -> crate::error::Problem {
    if server.withdraw(&member.id).await.is_ok() {
        return refusal;
    }
    refusal.or_try(crate::error::Remedy::new(format!(
        "The account {} was made and could not be taken back. Its password was told to nobody, \
         so nobody gets in with it. Remove it in the media server's own settings",
        member.name
    )))
}
