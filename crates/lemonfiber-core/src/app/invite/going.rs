//! Where an offer is going: to somebody already here, to an account of the stack's own, or to a
//! share with an account held outside it.

use super::declining::Page;
use super::refusals::{no_code_outside, not_told};
use super::sharing;
use super::standing::Held;
use crate::app::members::{stands, Stands};
use crate::app::targets::connected::there_before;
use crate::app::Ctx;
use crate::model::{InvitationEntry, InvitationStanding};
use crate::ports::service::Member;

/// Where an offer is going.
pub(super) enum Going {
    /// To somebody already in the household, who is only told the house's address.
    Joined(Member),
    /// To somebody who is offered an account.
    Offered {
        /// The page they answer it on.
        page: Page,
        /// The account they have, where they have one.
        already: Option<Member>,
        /// What was found there.
        standing: InvitationStanding,
    },
    /// To somebody the media server is shared with, whose account a service outside the stack
    /// holds.
    Shared {
        /// The host of that service.
        host: String,
        /// The share there is already, where one is.
        already: Option<Member>,
        /// Whether that one stood without an offer of lemonfiber's.
        shared_before: bool,
        /// What was found there.
        standing: InvitationStanding,
    },
}

impl Going {
    /// The account that is there, where one is.
    pub(super) const fn member(&self) -> Option<&Member> {
        match self {
            Self::Joined(member) => Some(member),
            Self::Offered { already, .. } | Self::Shared { already, .. } => already.as_ref(),
        }
    }

    /// What was found where the offer is going.
    pub(super) const fn standing(&self) -> InvitationStanding {
        match self {
            Self::Joined(_) => InvitationStanding::Joined,
            Self::Offered { standing, .. } | Self::Shared { standing, .. } => *standing,
        }
    }

    /// What is known before anything is made of what the invitation hands out.
    pub(super) fn entry(&self) -> InvitationEntry {
        match self {
            Self::Shared {
                host,
                shared_before,
                ..
            } => sharing::entry(host.clone(), *shared_before),
            Self::Joined(_) | Self::Offered { .. } => InvitationEntry::default(),
        }
    }
}

/// Where an offer on the account that is `already` there is going, with the page it is answered
/// on. Read before anything is made or reset.
///
/// An account no offer is recorded of is somebody's own, save one that opens to anybody without
/// a password: offering it closes it. One that was on a connected server before lemonfiber is
/// its person's own, whatever it opens to. Whether somebody took up an invitation is told by what is
/// on record of it and never by the account alone.
///
/// # Errors
///
/// Where that cannot be told, because offering the account again would put somebody out of it,
/// where no page answers an invitation, and where a code `with_code` is asked for an account
/// a service outside the stack holds.
pub(super) async fn going(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    held: &Held,
    already: Option<Member>,
    with_code: bool,
) -> Result<Going, Box<crate::error::Problem>> {
    if let Some(member) = already
        .as_ref()
        .filter(|member| there_before(ctx, &member.id))
    {
        return Ok(Going::Joined(member.clone()));
    }
    if let Some(host) = crate::app::targets::accounts_at(ctx, manifest) {
        if with_code {
            return Err(Box::new(no_code_outside(&host)));
        }
        return Ok(sharing_with(ctx, held, host, already).await);
    }
    let standing = match &already {
        None => InvitationStanding::Made,
        Some(member) => {
            let again = if member.last_seen.is_some() {
                InvitationStanding::Reset
            } else {
                InvitationStanding::Made
            };
            match stands(ctx, &member.id).await {
                Stands::In if held.offers.cut_off(member) => {
                    return Err(Box::new(not_told(&member.name)));
                }
                Stands::In if !member.claimed => again,
                Stands::In => return Ok(Going::Joined(member.clone())),
                Stands::OnlyInvited | Stands::Unfinished if member.last_seen.is_some() => again,
                Stands::OnlyInvited | Stands::Unfinished => InvitationStanding::Waiting,
                Stands::RanOut => again,
                Stands::NotKnown => return Err(Box::new(not_told(&member.name))),
            }
        }
    };
    Ok(Going::Offered {
        page: super::served(ctx, manifest, held.offers.keeps(already.as_ref())).await?,
        already,
        standing,
    })
}

/// Where an offer is going whose person has their account at `host`, `already` shared with or not.
async fn sharing_with(ctx: &Ctx, held: &Held, host: String, already: Option<Member>) -> Going {
    let shared_before = already
        .as_ref()
        .is_some_and(|member| !held.offers.contains_key(&member.id));
    let standing = match already {
        Some(member) if member.claimed => return Going::Joined(member),
        Some(ref member) if stands(ctx, &member.id).await == Stands::OnlyInvited => {
            InvitationStanding::Waiting
        }
        _ => InvitationStanding::Made,
    };
    Going::Shared {
        host,
        already,
        shared_before,
        standing,
    }
}
