//! The join link an invitation carries, and the claim token it holds.
//!
//! The link is what the companion opens: the address, certificate and identifier pairing
//! material names, the name to sign in as, when it lapses, and the invitation's secret, which
//! is the one its personal link carries too. The secret goes out once, in the links, and this
//! program keeps only its hash on the offer.

use lemonfiber_sidecar::TokenHash;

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

/// The secret of one invitation, and until when it opens anything.
pub(super) struct Secret {
    /// The secret itself, to go out in the invitation's links and nowhere else.
    pub(super) value: String,
    /// When the offer it is for lapses.
    pub(super) until: Instant,
}

/// The join link for `member`, offered with `standing`, its secret minted here, or why there is
/// none.
pub(super) async fn joining(ctx: &Ctx, member: &Member, standing: InvitationStanding) -> Joining {
    let secret = minted(ctx, &member.id, standing);
    carrying(ctx, member, standing, secret.as_ref()).await
}

/// The join link for `member`, offered with `standing`, or why there is none.
///
/// It carries `secret` for every standing but `joined`, which has nothing to claim and is
/// handed a link that only adds the house.
pub(super) async fn carrying(
    ctx: &Ctx,
    member: &Member,
    standing: InvitationStanding,
    secret: Option<&Secret>,
) -> Joining {
    let (expires, claim) = match (standing, secret) {
        (InvitationStanding::Joined, _) => (ctx.hours_ago(-HOURS_TO_CLAIM), None),
        (_, Some(secret)) => (secret.until, Some(secret.value.as_str())),
        (_, None) => {
            return Joining {
                join: None,
                unjoinable: Some(UNREADIED.to_owned()),
            }
        }
    };
    match crate::companion::paired(ctx).await {
        Ok(pairing) => Joining {
            join: Some(written(&pairing.material, expires, &member.name, claim)),
            unjoinable: None,
        },
        Err(problem) => unjoinable(&problem),
    }
}

/// Mint the secret of the offer recorded on `member` and record its hash there; nothing where
/// any step could not be taken, or where `standing` leaves nothing to claim.
pub(super) fn minted(ctx: &Ctx, member: &str, standing: InvitationStanding) -> Option<Secret> {
    if standing == InvitationStanding::Joined {
        return None;
    }
    let value = super::declining::minted(ctx)?;
    let mut until = None;
    crate::app::record::changed(ctx, RECORD, &mut |offers: &mut Offers| {
        until = with_claim(offers, member, &value);
    })
    .ok()?;
    until.map(|until| Secret { value, until })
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

/// Said where the invitation's secret could not be minted or recorded.
const UNREADIED: &str = "The app cannot be handed this invitation, because its secret could \
                         not be written down. Invite them again.";

#[cfg(test)]
mod tests;
