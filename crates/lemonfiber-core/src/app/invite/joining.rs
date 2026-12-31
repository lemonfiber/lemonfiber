//! The join link an invitation carries, and the claim token it holds.
//!
//! The link is what the companion opens: the address, certificate and identifier pairing
//! material names, the name to sign in as, when it lapses, and the invitation's secret, which
//! is the one its personal link carries too. The secret goes out once, in the links, and this
//! program keeps only its hash on the offer.

use crate::app::targets::connected::there_before;
use crate::app::Ctx;
use crate::companion::Material;
use crate::error::Problem;
use crate::instant::Instant;
use crate::invitation::HOURS_TO_CLAIM;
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

/// The join link for `member`, or why there is none.
///
/// It carries the `secret` of their invitation. Somebody already in the household has none to
/// claim with, and is handed a link that only adds the house. Somebody whose account was on a
/// connected server before lemonfiber is handed none at all.
pub(super) async fn carrying(ctx: &Ctx, member: &Member, secret: Option<&Secret>) -> Joining {
    if there_before(ctx, &member.id) {
        return Joining {
            join: None,
            unjoinable: Some(THERE_BEFORE.to_owned()),
        };
    }
    let (expires, claim) = match secret {
        None => (ctx.hours_ago(-HOURS_TO_CLAIM), None),
        Some(secret) => (secret.until, Some(secret.value.as_str())),
    };
    match crate::companion::paired(ctx).await {
        Ok(pairing) => Joining {
            join: Some(written(&pairing.material, expires, &member.name, claim)),
            unjoinable: None,
        },
        Err(problem) => unjoinable(&problem),
    }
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

#[cfg(test)]
mod tests;
