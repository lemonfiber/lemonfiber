//! What an invited account starts with, and what opens it.
//!
//! The account holds a password nobody is told: random, or a one-time code where the operator
//! asked for one. It is sealed under the invitation's secret, which goes out in the links and
//! is kept nowhere, and what is sealed goes to the service that answers invitations.
//!
//! **An offer is written down before its account holds that password, and dated again once it
//! does**, no earlier than the media server dates the change itself. So a password moving after
//! the date an offer carries is always somebody's own, and an offer that was cut off between
//! the two says that it is unfinished.

use lemonfiber_ports::sealing::{seal, Bound};
use lemonfiber_sidecar::TokenHash;

use super::joining::Secret;
use crate::app::Ctx;
use crate::error::{codes, Problem, Remedy};
use crate::instant::Instant;
use crate::invitation::{Offer, Offers, RECORD, SECONDS_TO_CLAIM};
use crate::ports::service::{Household, Member};

/// How many random bytes an invitation's secret is made of.
const SECRET_BYTES: usize = 16;

/// How many random bytes the password nobody is told is made of.
const PASSWORD_BYTES: usize = 32;

/// How many random bytes a password is sealed with once.
const NONCE_BYTES: usize = 12;

/// The letters a one-time code is made of: no vowel, so it spells nothing, and neither `l` nor
/// `y`, so nothing in it is mistaken.
const LETTERS: &[u8; 19] = b"bcdfghjkmnpqrstvwxz";

/// How many letters a one-time code has.
const CODE_LETTERS: usize = 10;

/// How many random bytes a one-time code is drawn from: each letter takes one, and some are
/// passed over.
const CODE_BYTES: usize = 64;

/// How many values of a byte stand for a letter: the most that give every letter as many.
const FAIR: u8 = 247;

/// What an account is offered with. It is neither logged nor kept: the password is for the
/// media server and the secret for the links.
pub(super) struct Drawn {
    /// The secret the links carry.
    secret: String,
    /// The password the account holds until somebody chooses one.
    password: String,
    /// What it is sealed with, used once.
    nonce: [u8; NONCE_BYTES],
    /// Whether the password is a one-time code.
    code: bool,
}

impl Drawn {
    /// The password, for the media server.
    pub(super) fn password(&self) -> &str {
        &self.password
    }

    /// The one-time code, where one was asked for.
    pub(super) fn code(&self) -> Option<String> {
        self.code.then(|| self.password.clone())
    }

    /// The password sealed under the secret, for `account` as it is `offered`.
    ///
    /// # Errors
    ///
    /// Where the secret is none a password can be sealed under.
    fn sealed(&self, account: &str, offered: Instant) -> Result<String, Box<Problem>> {
        let bound = Bound {
            account,
            issued: offered.seconds(),
        };
        seal(&self.secret, bound, self.nonce, &self.password).ok_or_else(|| Box::new(undrawn()))
    }
}

/// What the next account is offered with, a one-time code where `with_code`.
///
/// # Errors
///
/// Where this machine supplies no randomness.
pub(super) fn drawn(ctx: &Ctx, with_code: bool) -> Result<Drawn, Box<Problem>> {
    let random = ctx.seams.random.as_ref();
    let password = if with_code {
        random.bytes(CODE_BYTES).and_then(|bytes| lettered(&bytes))
    } else {
        random
            .bytes(PASSWORD_BYTES)
            .map(|bytes| crate::secret::render(&bytes))
    };
    let secret = random
        .bytes(SECRET_BYTES)
        .map(|bytes| crate::secret::render(&bytes));
    let nonce = random
        .bytes(NONCE_BYTES)
        .and_then(|bytes| bytes.try_into().ok());
    match (secret, password, nonce) {
        (Some(secret), Some(password), Some(nonce)) => Ok(Drawn {
            secret,
            password,
            nonce,
            code: with_code,
        }),
        _ => Err(Box::new(undrawn())),
    }
}

/// A one-time code from random `bytes`, or none where too many of them stand for no letter.
fn lettered(bytes: &[u8]) -> Option<String> {
    let letters: String = bytes
        .iter()
        .filter(|byte| **byte < FAIR)
        .filter_map(|byte| LETTERS.get(usize::from(*byte) % LETTERS.len()))
        .map(|letter| char::from(*letter))
        .take(CODE_LETTERS)
        .collect();
    (letters.len() == CODE_LETTERS).then_some(letters)
}

/// Date the offer on `member` again now that its account holds what was `drawn` for it, begun at
/// `began`, and have the secret open it. The secret comes back, to go out in the links.
///
/// # Errors
///
/// Where it cannot be sealed or written down: the offer then stays unfinished.
pub(super) async fn finished(
    ctx: &Ctx,
    server: &dyn Household,
    member: &Member,
    began: Instant,
    drawn: &Drawn,
) -> Result<Secret, Box<Problem>> {
    let offered = dated_by(server, member, began).await.max(ctx.stamp());
    let sealed = drawn.sealed(&member.id, offered)?;
    let offer = Offer {
        offered,
        lapses: offered.later(SECONDS_TO_CLAIM),
        claim: Some(TokenHash::of(&drawn.secret)),
        sealed: Some(sealed),
        code: drawn.code,
        unfinished: false,
    };
    let until = offer.lapses;
    crate::app::record::changed(ctx, RECORD, &mut |offers: &mut Offers| {
        offers.insert(member.id.clone(), offer.clone());
    })
    .map(|()| Secret {
        value: drawn.secret.clone(),
        until,
    })
}

/// When the media server dates the last change of `member`'s password since `began`, or `began`
/// where it names none.
async fn dated_by(server: &dyn Household, member: &Member, began: Instant) -> Instant {
    let changed = server.passwords_changed(began.earlier(1)).await;
    changed
        .map(|record| record.changed)
        .unwrap_or_default()
        .into_iter()
        .filter(|one| one.member == member.id)
        .filter_map(|one| one.at)
        .fold(began, Instant::max)
}

/// Said where this machine gives no randomness to draw a password from.
fn undrawn() -> Problem {
    Problem::new(
        codes::invite::UNDRAWN,
        "this machine gave no random password to offer an account with, so nothing was offered",
        "An invited account holds a password nobody is told until somebody chooses their own, \
         and one that is not random could be guessed",
        Remedy::new("Run this again"),
    )
}

#[cfg(test)]
mod tests;
