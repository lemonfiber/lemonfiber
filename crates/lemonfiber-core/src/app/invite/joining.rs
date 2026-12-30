//! The join link an invitation carries, and the claim token it holds.
//!
//! The link is what the companion opens: the address, certificate and identifier pairing
//! material names, the name to sign in as, when it lapses, and a claim token. The token
//! goes out once, in the link, and this program keeps only its hash on the offer.

use lemonfiber_sidecar::TokenHash;

use crate::app::targets::connected::there_before;
use crate::app::Ctx;
use crate::companion::Material;
use crate::error::Problem;
use crate::instant::Instant;
use crate::invitation::{Offers, HOURS_TO_CLAIM, RECORD};
use crate::model::InvitationStanding;
use crate::ports::service::Member;

/// Where the companion opens an invitation.
const JOIN: &str = "lemonfiber://join";

/// What an invitation says about the app: the link it opens, or why there is none.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Joining {
    /// The link, where one could be made.
    pub(super) join: Option<String>,
    /// Why there is no link, where there is none.
    pub(super) unjoinable: Option<String>,
}

/// The join link for `member`, offered with `standing`, or why there is none.
///
/// A claim token is minted and its hash recorded on the offer for every standing but
/// `joined`, which has nothing to claim and is handed a link that only adds the house. Somebody
/// whose account was on a connected server before lemonfiber is handed none at all.
pub(super) async fn joining(ctx: &Ctx, member: &Member, standing: InvitationStanding) -> Joining {
    if there_before(ctx, &member.id) {
        return Joining {
            join: None,
            unjoinable: Some(THERE_BEFORE.to_owned()),
        };
    }
    let material = match crate::companion::paired(ctx).await {
        Ok(pairing) => pairing.material,
        Err(problem) => return unjoinable(&problem),
    };
    let ready = if standing == InvitationStanding::Joined {
        Some((ctx.hours_ago(-HOURS_TO_CLAIM), None))
    } else {
        claimed(ctx, &member.id)
    };
    let Some((expires, claim)) = ready else {
        return Joining {
            join: None,
            unjoinable: Some(UNREADIED.to_owned()),
        };
    };
    Joining {
        join: Some(written(&material, expires, &member.name, claim.as_deref())),
        unjoinable: None,
    }
}

/// Mint a claim token for the offer recorded on `member`, record its hash, and say when
/// the offer lapses; nothing where any step could not be taken.
fn claimed(ctx: &Ctx, member: &str) -> Option<(Instant, Option<String>)> {
    let token = super::declining::minted(ctx)?;
    let mut lapses = None;
    crate::app::record::changed(ctx, RECORD, &mut |offers: &mut Offers| {
        lapses = with_claim(offers, member, &token);
    })
    .ok()?;
    lapses.map(|lapses| (lapses, Some(token)))
}

/// Put `token`'s hash on `member`'s offer, which must already be recorded, and say when that
/// offer lapses.
fn with_claim(offers: &mut Offers, member: &str, token: &str) -> Option<Instant> {
    let offer = offers.get_mut(member)?;
    offer.claim = Some(TokenHash::of(token));
    Some(offer.lapses)
}

/// The link itself: [`JOIN`] and its parameters, in a fixed order, each percent-encoded.
#[must_use]
fn written(material: &Material, expires: Instant, name: &str, claim: Option<&str>) -> String {
    let mut rest = vec![("name", name)];
    if let Some(claim) = claim {
        rest.push(("claim", claim));
    }
    crate::companion::linked(JOIN, material, expires, &rest)
}

/// Why there is no join link, from what refused the pairing material it is built on.
fn unjoinable(problem: &Problem) -> Joining {
    let remedy = problem
        .remedies
        .first()
        .map(|remedy| format!(" {}.", remedy.action))
        .unwrap_or_default();
    Joining {
        join: None,
        unjoinable: Some(format!(
            "The app cannot be handed this invitation, because {}.{remedy}",
            problem.summary
        )),
    }
}

/// Said of somebody whose account lemonfiber did not make.
const THERE_BEFORE: &str = "They had this account on that media server before lemonfiber, so \
                            nothing about it was changed. They sign in with the password they \
                            have there.";

/// Said where the claim token could not be minted or recorded.
const UNREADIED: &str = "The app cannot be handed this invitation, because its claim could \
                         not be written down. It can still be claimed at the sign-in address.";

#[cfg(test)]
mod tests;
