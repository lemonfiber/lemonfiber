//! Making the account somebody is invited to, or none of it.

use lemonfiber_contract::capabilities::identity::source;

use super::declining::{self, Page};
use super::handing::{self, Drawn};
use super::joining::Secret;
use super::offering;
use super::standing::Held;
use crate::app::Ctx;
use crate::model::EnteredBefore;
use crate::ports::service::{Allowed, Member};

/// Make the account, holding what was `drawn` for it, and date and ready it — or none of it.
///
/// **An account that fails any of it is taken back.** All of it is part of what the offer
/// promises: a window, a link that opens it, and an account narrowed as the operator chose and
/// bounded against a stranger guessing at it.
///
/// That it is being made is written down before the call that makes it. Where the answer to
/// that call never comes, the account may be there all the same, and what is written down is
/// what has the operator told of it.
///
/// Answered with whether somebody was in it before its password stood.
pub(super) async fn made(
    ctx: &Ctx,
    server: &dyn source::Fills,
    held: &Held,
    name: &str,
    allowed: Option<&Allowed>,
    (page, drawn): (&Page, &Drawn),
) -> Result<(Member, Secret, Option<EnteredBefore>), Box<crate::error::Problem>> {
    let member = account(ctx, server, name, Some(drawn.password())).await?;
    let before = Some(EnteredBefore::told(member.entered));
    match readied(ctx, server, held, &member, allowed, (page, drawn)).await {
        Ok(secret) => Ok((member, secret, before)),
        Err(refusal) => Err(Box::new(
            undone(server, &member, *refusal, Left::Closed).await,
        )),
    }
}

/// What an account that was made and could not be taken back is to whoever finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Left {
    /// One holding a password nobody was told.
    Closed,
    /// A share its person can accept with the account they have outside the stack.
    Shared,
}

impl Left {
    /// What it is, said after the account was named.
    const fn said(self) -> &'static str {
        match self {
            Self::Closed => "Its password was told to nobody, so nobody gets in with it.",
            Self::Shared => "Its person can accept it all the same.",
        }
    }
}

/// Make an account called `name`, holding `password` where one is given: written down before the
/// call that makes it, so the operator is told of one whose answer never comes.
///
/// # Errors
///
/// Where it cannot be written down, and where the media server did not say that it made it.
pub(super) async fn account(
    ctx: &Ctx,
    server: &dyn source::Fills,
    name: &str,
    password: Option<&str>,
) -> Result<Member, Box<crate::error::Problem>> {
    offering::making(ctx, name, true)?;
    let left = if password.is_some() {
        Left::Closed
    } else {
        Left::Shared
    };
    match server.invite(name, password).await {
        Ok(member) => Ok(member),
        Err(failure) => {
            let refusal = crate::error::Diagnose::problem(&failure);
            Err(Box::new(unanswered(ctx, server, name, refusal, left).await))
        }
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
    let began = offering::begun(ctx, held, (member, true), offering::unrecorded)?;
    offering::guarded(server, member, allowed, true).await?;
    let secret = handing::finished(ctx, server, member, began, drawn).await?;
    declining::handed_over(ctx, server, page, member)
        .await
        .ok_or_else(|| Box::new(declining::not_handed_over(&member.name)))?;
    Ok(secret)
}

/// What is said where the media server did not say that it made an account called `name`: the
/// refusal, and that the account may be there all the same unless the household holds none.
///
/// One found by that name is not taken back: nothing says that this run made it, and somebody may
/// have made it by hand. What was written down stays then, so it is named to the operator.
async fn unanswered(
    ctx: &Ctx,
    server: &dyn source::Fills,
    name: &str,
    refusal: crate::error::Problem,
    left: Left,
) -> crate::error::Problem {
    let asked = name.to_lowercase();
    let gone = server.household().await.is_ok_and(|household| {
        household
            .iter()
            .all(|member| member.name.to_lowercase() != asked)
    });
    if gone && offering::making(ctx, name, false).is_ok() {
        return refusal;
    }
    refusal.or_try(
        crate::error::Remedy::new(format!(
        "An account called {name} may have been made all the same. {} Give its person a way in, \
         or remove it in the media server's own settings",
        left.said()
    ))
        .with_detail(crate::commands::reissue(name)),
    )
}

/// Take back an account a refused offer made, saying so on the refusal.
///
/// Where the media server will not take it back either, the refusal says which account
/// was left and what it is, because that is now the operator's to remove.
pub(super) async fn undone(
    server: &dyn source::Fills,
    member: &Member,
    refusal: crate::error::Problem,
    left: Left,
) -> crate::error::Problem {
    if server.withdraw(&member.id).await.is_ok() {
        return refusal;
    }
    refusal.or_try(crate::error::Remedy::new(format!(
        "The account {} was made and could not be taken back. {} Remove it in the media \
         server's own settings",
        member.name,
        left.said()
    )))
}
