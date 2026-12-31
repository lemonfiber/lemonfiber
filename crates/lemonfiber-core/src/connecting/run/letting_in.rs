//! Being let in to a server that was put in place: by the code its owner approves there or by
//! one sign-in of theirs, which makes the one account lemonfiber has there, its password
//! kept and its name written down before it is asked for.

use super::{changed, coded, named, read, same, standing, standing_now, started, Candidate, DOING};
use crate::app::targets::connected::{begin, settle, Account, Connected, Reach};
use crate::app::targets::{self, MediaServer};
use crate::app::{Ctx, SigningIn};
use crate::connecting::refusing;
use crate::error::{Diagnose, Problem};
use crate::model::{ConnectionReport, ConnectionStanding};
use crate::ports::service::{Connecting as _, LetIn, LetInBy, OwnAccount};

/// How many names are tried for the account where one is taken.
const NAMES: usize = 5;

/// Ask whether the server's owner let lemonfiber in, or sign in once as `signing_in` in its
/// place; once they did, make lemonfiber's own account and connect everything through it.
pub(super) async fn let_in(
    ctx: &Ctx,
    signing_in: Option<&SigningIn>,
) -> Result<ConnectionReport, Box<Problem>> {
    let connected = standing_now(ctx)?;
    let waiting = standing(&connected);
    if ctx.dry_run || connected.account.is_some() {
        return Ok(waiting);
    }
    let candidate = Candidate::here(ctx)?;
    let adapter = candidate.asked(ctx).await?;
    same(&candidate, &adapter, &connected).await?;
    let password = minted(ctx, &candidate.server)?;
    let by = signing_in.map_or(LetInBy::Code {}, |one| LetInBy::SigningIn {
        name: one.name.clone(),
        password: one.password.clone(),
    });
    let mut came = (LetIn::NameTaken {}, String::new());
    for nth in 0..NAMES {
        let account = OwnAccount {
            name: named(&connected.mark, nth),
            password: password.clone(),
        };
        asking_for(ctx, &connected.server.id, &account.name)?;
        let let_in = adapter
            .let_in(&by, &account)
            .await
            .map_err(|failure| candidate.silent(&failure))?;
        if !matches!(let_in, LetIn::Made { .. }) {
            changed(ctx, &mut |connected| {
                settle(&mut connected.letting_in, &account.name);
            })?;
        }
        came = (let_in, account.name);
        if came.0 != (LetIn::NameTaken {}) {
            break;
        }
    }
    let told = |standing| {
        Ok(ConnectionReport {
            standing,
            ..waiting.clone()
        })
    };
    match came {
        (LetIn::Made { id }, name) => made(ctx, Account { name, id }, &password).await,
        (LetIn::Waiting {}, _) => told(ConnectionStanding::Waiting),
        (LetIn::NotTheirs {}, _) => told(ConnectionStanding::NotTheirs),
        (LetIn::NoAdministrator {}, _) => told(ConnectionStanding::NoAdministrator),
        (LetIn::NameTaken {}, _) => Err(Box::new(refusing::names_taken(&connected.mark))),
        (LetIn::Lapsed {}, _) => {
            let code = coded(ctx, &candidate, &adapter).await?;
            Ok(ConnectionReport {
                standing: ConnectionStanding::Lapsed,
                ..standing(&Connected { code, ..connected })
            })
        }
    }
}

/// Write down that an account called `name` is asked for at the server with the id `server`,
/// while that is the one connected and nobody began to leave it.
///
/// # Errors
///
/// Where it is not, and where the record cannot be written.
fn asking_for(ctx: &Ctx, server: &str, name: &str) -> Result<(), Box<Problem>> {
    let mut stands = false;
    changed(ctx, &mut |connected| {
        stands = connected.server.id == server
            && connected.account.is_none()
            && connected.leaving.is_none()
            && !connected.returning;
        if stands {
            begin(&mut connected.letting_in, name);
        }
    })?;
    if stands {
        Ok(())
    } else {
        let now = standing_now(ctx)?;
        Err(Box::new(refusing::already(&now.server.name)))
    }
}

/// The password lemonfiber's own account there has: the one it recorded before, or one it
/// mints and records before it is used, so an account made in a run that was cut off is one
/// it can still sign in to.
fn minted(ctx: &Ctx, server: &MediaServer) -> Result<String, Box<Problem>> {
    if let Some(held) = targets::recorded_secret(ctx, &server.setting) {
        return Ok(held);
    }
    let password = crate::secret::generate(ctx.seams.random.as_ref())
        .ok_or_else(|| Box::new(refusing::no_randomness()))?;
    targets::record_secret(ctx, &server.setting, &password, DOING)
        .map_err(|why| Box::new(why.problem()))?;
    Ok(password)
}

/// Write down the `account` lemonfiber made there, hand its `password` to the server's
/// filler, and connect the services beside it.
async fn made(
    ctx: &Ctx,
    account: Account,
    password: &str,
) -> Result<ConnectionReport, Box<Problem>> {
    changed(ctx, &mut |connected| {
        connected.letting_in.retain(|name| *name != account.name);
        connected.account = Some(account.clone());
        connected.code = None;
    })?;
    let candidate = Candidate::here(ctx)?;
    candidate
        .server
        .hand_upstream(ctx, password)
        .map_err(|why| candidate.unwritten(&why))?;
    reachable(ctx, &candidate).await?;
    let seeded = Box::pin(crate::seed::run::seeded(ctx, false)).await?;
    Ok(ConnectionReport {
        unwired: seeded.outstanding().len(),
        ..read(ctx)?
    })
}

/// Let everything in the stack that asks for the media server reach the one that let lemonfiber
/// in, once nothing beside it holds a credential for the one that stood there before.
///
/// # Errors
///
/// Why it could not be started so, which the next time the stack is wired does.
pub(super) async fn reachable(ctx: &Ctx, candidate: &Candidate) -> Result<(), Box<Problem>> {
    changed(ctx, &mut |connected| connected.reach = Reach::Opening)?;
    started(ctx, candidate).await?;
    changed(ctx, &mut |connected| connected.reach = Reach::Open)
}

#[cfg(test)]
mod tests;
