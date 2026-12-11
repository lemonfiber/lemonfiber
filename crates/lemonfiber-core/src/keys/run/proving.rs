//! What proves who asked for a mint over the web API: the minter's password, or a
//! signature over a challenge by one of the operator's device keys, a phone's over the
//! mint's lines or a browser's assertion over their digest, each by a key made that way.

use std::net::IpAddr;

use crate::app::admitting::{proves_the_member, proves_the_operator, Door, PASSWORD};
use crate::app::Ctx;
use crate::device_keys::assertion::{asserted, Assertion, Unasserted};
use crate::device_keys::attestation::webauthn::Console;
use crate::device_keys::proof::Mint;
use crate::device_keys::run::{
    challenge_not_standing, copied, misproved, not_the_console, signature_wrong, standing, used,
    user_not_verified,
};
use crate::error::codes::device::COUNT_DID_NOT_RISE;
use crate::error::Problem;
use crate::keys::Minter;

/// How a mint proves who asked.
#[derive(Clone, PartialEq, Eq)]
pub enum Proof {
    /// The minter's password, which the asker gives when asked.
    Password,
    /// A signature over a challenge by one of the operator's device keys.
    Device {
        /// The device key's name.
        name: String,
        /// The challenge it signed.
        challenge: String,
        /// The signature it made.
        signature: String,
        /// The session the challenge was issued to.
        session: String,
    },
    /// A browser's assertion over a challenge by one of the operator's device keys.
    Browser {
        /// The device key's name.
        name: String,
        /// The challenge it answers.
        challenge: String,
        /// The assertion it made.
        assertion: Assertion,
        /// The session the challenge was issued to.
        session: String,
        /// The console the request came from, where it came from one this stack serves.
        console: Option<Console>,
    },
}

impl std::fmt::Debug for Proof {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Password => out.write_str("Password"),
            Self::Device { name, .. } => out
                .debug_struct("Device")
                .field("name", name)
                .finish_non_exhaustive(),
            Self::Browser { name, .. } => out
                .debug_struct("Browser")
                .field("name", name)
                .finish_non_exhaustive(),
        }
    }
}

/// A proof, and the address the request carrying it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proving {
    /// What proves who asked.
    pub proof: Proof,
    /// Where the request came from, where it came over a socket.
    pub from: Option<IpAddr>,
}

/// The device key that proved `mint` for `by`, nothing where the password did, or the
/// refusal where neither proves them.
pub(super) async fn proved(
    ctx: &Ctx,
    by: &Minter,
    mint: &Mint<'_>,
    proving: Proving,
) -> Result<Option<String>, Box<Problem>> {
    let now = ctx.seams.clock.now();
    match (proving.proof, by) {
        (Proof::Device { .. } | Proof::Browser { .. }, Minter::Member { .. }) => Err(not_yours()),
        (
            Proof::Device {
                name,
                challenge,
                signature,
                session,
            },
            Minter::Operator,
        ) => {
            let spent = Spent {
                name: &name,
                challenge: &challenge,
                session: &session,
                from: proving.from,
            };
            by_device(ctx, spent, |record| {
                let signed = record.browser.is_none()
                    && record
                        .key()
                        .is_some_and(|key| mint.proved(&challenge, &signature, &key));
                if signed {
                    Ok(None)
                } else {
                    Err(Unasserted::Wrong)
                }
            })
            .await
        }
        (
            Proof::Browser {
                name,
                challenge,
                assertion,
                session,
                console,
            },
            Minter::Operator,
        ) => {
            let Some(console) = console else {
                return Err(Box::new(not_the_console()));
            };
            let spent = Spent {
                name: &name,
                challenge: &challenge,
                session: &session,
                from: proving.from,
            };
            by_device(ctx, spent, |record| {
                let (Some(key), Some(_)) = (record.key(), record.browser.as_ref()) else {
                    return Err(Unasserted::Wrong);
                };
                asserted(&assertion, mint, &challenge, &console, &key).map(Some)
            })
            .await
        }
        (Proof::Password, Minter::Member { .. }) if !super::members_may_mint(ctx) => Ok(None),
        (Proof::Password, Minter::Operator) => {
            let password = ctx.asking.secret(PASSWORD);
            answered(proves_the_operator(ctx, &password, proving.from, now).await)
        }
        (Proof::Password, Minter::Member { id }) => {
            let password = ctx.asking.secret(PASSWORD);
            answered(proves_the_member(ctx, id, &password, proving.from, now).await)
        }
    }
}

/// The device key a mint names, the challenge it answers and whom that was issued to.
#[derive(Debug, Clone, Copy)]
struct Spent<'a> {
    /// The device key's name.
    name: &'a str,
    /// The challenge.
    challenge: &'a str,
    /// The session it was issued to.
    session: &'a str,
    /// Where the request came from, where it came over a socket.
    from: Option<IpAddr>,
}

/// The device key named in `spent`, once the challenge stood for it and `checked` says
/// what it was asked proves the mint, giving the count its authenticator reached where
/// a browser's did.
async fn by_device(
    ctx: &Ctx,
    spent: Spent<'_>,
    checked: impl FnOnce(&crate::device_keys::Record) -> Result<Option<u32>, Unasserted>,
) -> Result<Option<String>, Box<Problem>> {
    let now = ctx.seams.clock.now();
    let record = standing(ctx, spent.name).await?;
    let attempts = &ctx.admitting.attempts;
    let ticket = attempts
        .taken(spent.from, None, now)
        .await
        .map_err(crate::app::admitting::Caller::held)?;
    let stood = ctx
        .admitting
        .challenges
        .spent(spent.challenge, spent.session, spent.name, now)
        .await;
    if !stood {
        attempts.forgiven(&ticket).await;
        return Err(Box::new(challenge_not_standing()));
    }
    let count = match checked(&record) {
        Ok(count) => count,
        Err(Unasserted::NotTheConsole) => return Err(Box::new(not_the_console())),
        Err(Unasserted::UserNotVerified) => return Err(Box::new(user_not_verified())),
        Err(Unasserted::Wrong) => {
            misproved(ctx, &record).await;
            return Err(Box::new(signature_wrong()));
        }
    };
    if let Err(problem) = used(ctx, spent.name, count).await {
        if problem.code == COUNT_DID_NOT_RISE {
            copied(ctx, &record).await;
        }
        return Err(problem);
    }
    attempts.right(&ticket, Door::Operator, now).await;
    Ok(Some(spent.name.to_owned()))
}

fn answered(proved: Result<bool, std::time::Duration>) -> Result<Option<String>, Box<Problem>> {
    match proved {
        Ok(true) => Ok(None),
        Ok(false) => Err(crate::app::admitting::not_the_password()),
        Err(left) => Err(crate::app::admitting::Caller::held(left)),
    }
}

fn not_yours() -> Box<Problem> {
    let refused = crate::app::admitting::Caller::not_yours();
    Box::new(Problem {
        summary: "Device keys are the operator's, and only theirs.".to_owned(),
        ..*refused
    })
}
