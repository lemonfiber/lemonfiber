//! Registering a device key, and the challenges one is asked to sign.

use crate::app::Ctx;
use crate::error::{Diagnose, Problem};
use crate::instant::Instant;
use crate::journal::Kind;
use crate::keys::names_a_key;

use super::browsing::{not_the_console, unmade};
use super::heard::{heard, Heard};
use super::refused::{
    bad_name, challenge_not_standing, key_taken, name_taken, no_attestation, no_challenge,
    not_p256, nowhere, unproved,
};
use super::{at, changed, journalled, password, refused, standing, trusted};
use crate::device_keys::attestation::webauthn::{self, Asked, Console};
use crate::device_keys::{
    authenticator, decoded, Attestation, Browser, Challenged, PublicKey, Record, Registered,
};

/// What a registration challenge is held against in place of a device key's name, which
/// no device key can hold.
pub(crate) const REGISTERING: &str = "";

/// What a registration is asked with besides its name.
#[derive(Debug, Clone, Copy)]
pub struct Registering<'a> {
    /// The public half, as its `SubjectPublicKeyInfo` in base64url, where a phone sent one.
    pub public_key: Option<&'a str>,
    /// The attestation of where the key lives, where one was sent.
    pub attestation: Option<&'a Attestation>,
    /// The session a browser's registration challenge was issued to.
    pub session: &'a str,
    /// The console a browser's registration was made at, where it was made at one.
    pub console: Option<&'a Console>,
}

/// A challenge for the device key holding `name` to sign, issued to `session`.
///
/// # Errors
///
/// A [`Problem`] where no active device key holds the name, or this machine supplies no
/// randomness to draw one from.
pub async fn challenged(ctx: &Ctx, name: &str, session: &str) -> Result<Challenged, Box<Problem>> {
    standing(ctx, name).await?;
    issued(ctx, name, session).await
}

/// A challenge for a browser to register a device key with, issued to `session`.
///
/// # Errors
///
/// A [`Problem`] where this machine supplies no randomness to draw one from.
pub async fn registering(ctx: &Ctx, session: &str) -> Result<Challenged, Box<Problem>> {
    issued(ctx, REGISTERING, session).await
}

/// A challenge held against `device`, issued to `session`.
async fn issued(ctx: &Ctx, device: &str, session: &str) -> Result<Challenged, Box<Problem>> {
    let issued = ctx
        .admitting
        .challenges
        .issued(
            ctx.seams.random.as_ref(),
            session,
            device,
            ctx.seams.clock.now(),
        )
        .await
        .ok_or_else(|| Box::new(no_challenge()))?;
    Ok(Challenged {
        challenge: issued.challenge,
        expires: Instant::of(issued.expires),
    })
}

/// Register a device key, once its attestation vouches for it.
///
/// # Errors
///
/// A [`Problem`] where the name cannot name one or is taken, the public half is not a
/// P-256 key or is registered already, the attestation is missing, does not verify,
/// places the key in software or names an app or a model this stack does not trust, a
/// browser's answers no challenge standing for the session, or the record or the journal
/// cannot be read or written.
pub async fn register(
    ctx: &Ctx,
    name: &str,
    asked: Registering<'_>,
) -> Result<Registered, Box<Problem>> {
    if !names_a_key(name) || crate::device_keys::RESERVED.contains(&name) {
        return Err(Box::new(bad_name(name)));
    }
    let path = at(ctx).ok_or_else(|| Box::new(nowhere()))?;
    let under = password(ctx).ok_or_else(|| Box::new(nowhere()))?;
    let now = ctx.seams.clock.now();
    let record = match asked.attestation {
        Some(Attestation::Webauthn {
            attestation_object,
            client_data,
        }) => {
            let console = asked.console.ok_or_else(|| Box::new(not_the_console()))?;
            let made = browser(
                ctx,
                name,
                attestation_object,
                client_data,
                console,
                asked.session,
            )
            .await?;
            Record {
                name: name.to_owned(),
                public_key: made.key.written(),
                fingerprint: made.key.fingerprint(),
                backing: made.backing,
                app: authenticator::maker(&made.model),
                registered: Instant::of(now),
                under,
                used: None,
                revoked: None,
                browser: Some(Browser {
                    credential: made.credential,
                    count: made.count,
                }),
            }
        }
        phone => {
            let key = asked
                .public_key
                .and_then(PublicKey::read)
                .ok_or_else(|| Box::new(not_p256()))?;
            let Some(attestation) = phone else {
                return Err(refused(ctx, name, no_attestation()).await);
            };
            let trusted = trusted(ctx).map_err(|failure| Box::new(failure.problem()))?;
            let attested = match attestation.verified(&key, &trusted, now) {
                Ok(attested) => attested,
                Err(why) => return Err(refused(ctx, name, unproved(&why)).await),
            };
            Record {
                name: name.to_owned(),
                public_key: key.written(),
                fingerprint: key.fingerprint(),
                backing: attested.backing,
                app: attested.app.written(),
                registered: Instant::of(now),
                under,
                used: None,
                revoked: None,
                browser: None,
            }
        }
    };
    kept(ctx, &path, record).await
}

/// What a browser's registration, `object` and `client` in base64url as it sent them at
/// `console`, vouches for, once the challenge it answers is spent for `session`.
async fn browser(
    ctx: &Ctx,
    name: &str,
    object: &str,
    client: &str,
    console: &Console,
    session: &str,
) -> Result<webauthn::Made, Box<Problem>> {
    let unverified = || unmade(&webauthn::Unmade::Unverified);
    let (Some(object), Some(client)) = (decoded(object), decoded(client)) else {
        return Err(refused(ctx, name, unverified()).await);
    };
    let Some(challenge) = webauthn::challenge_of(&client) else {
        return Err(refused(ctx, name, unverified()).await);
    };
    let now = ctx.seams.clock.now();
    let stood = ctx
        .admitting
        .challenges
        .spent(&challenge, session, REGISTERING, now)
        .await;
    if !stood {
        return Err(Box::new(challenge_not_standing()));
    }
    let settings = crate::app::targets::beside_env(ctx, crate::config::paths::SETTINGS);
    let trusted = authenticator::trusted(settings.as_deref())
        .map_err(|failure| Box::new(failure.problem()))?;
    let metadata = super::importing::kept(ctx)?;
    let asked = Asked {
        challenge: &challenge,
        console,
    };
    match webauthn::made(&object, &client, asked, metadata.as_ref(), &trusted, now) {
        Ok(made) => Ok(made),
        Err(why) => Err(refused(ctx, name, unmade(&why)).await),
    }
}

/// Keep `record` at `path`, once no device key holds its name or its public half, and
/// tell the operator.
async fn kept(
    ctx: &Ctx,
    path: &std::path::Path,
    record: Record,
) -> Result<Registered, Box<Problem>> {
    let added = record.clone();
    changed(ctx, path, move |ctx, kept| {
        if let Some(held) = kept.named(&added.name) {
            return Err(Box::new(name_taken(held)));
        }
        if let Some(held) = kept.holding(&added.fingerprint) {
            return Err(Box::new(key_taken(held)));
        }
        journalled(
            ctx,
            &added.name,
            Kind::DeviceKeyRegistered {
                name: added.name.clone(),
                backing: added.backing.written().to_owned(),
            },
        )?;
        kept.keys.push(added.clone());
        Ok(())
    })
    .await?;
    heard(ctx, &record, &Heard::Registered).await;
    Ok(Registered::from(&record))
}
