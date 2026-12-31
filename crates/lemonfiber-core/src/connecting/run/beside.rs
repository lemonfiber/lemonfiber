//! What the services beside the media server hold for it, let go of before another server stands
//! in its place.
//!
//! Each name lemonfiber mints a key under has a rule here. A service that reads the server's
//! credential out of its environment holds it for as long as it runs, so nothing is connected
//! beside one.

use lemonfiber_contract::capabilities::invite::decline;

use super::Candidate;
use crate::app::invite::declining;
use crate::app::Ctx;
use crate::app_keys::{DECLINE_APP, GATE_APP, MINTED_FOR};
use crate::connecting::refusing;
use crate::error::{Diagnose as _, Problem};

/// Refuse where a service beside `candidate`'s server is handed its credential in its
/// environment.
///
/// # Errors
///
/// The refusal, naming each, and where the stack or what is installed cannot be read.
pub(super) fn holding_nothing(ctx: &Ctx, candidate: &Candidate) -> Result<(), Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|why| Box::new(why.problem()))?;
    let register = crate::app::plugins::read(ctx)?;
    let handed = crate::seed::run::handed_the_credential_of(
        ctx,
        &manifest,
        register.installed(),
        &candidate.services(),
    );
    if handed.is_empty() {
        Ok(())
    } else {
        Err(Box::new(refusing::credential_beside(&handed.join(", "))))
    }
}

/// Refuse where the decline service cannot be told whose locks it may take over: it would take
/// over those of everybody whose account was there before.
///
/// # Errors
///
/// The refusal, naming the plugin to update, and where the stack cannot be read.
pub(super) fn told_whose(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|why| Box::new(why.problem()))?;
    let fillers = crate::app::targets::fillers_here(ctx, &manifest);
    let filler = fillers.filling(decline::CAPABILITY).map(|(one, _)| one);
    if declining::service(&manifest.services).is_none() && filler.is_none() {
        return Ok(());
    }
    let named = |one: &crate::wiring::Filler| one.brought_by().unwrap_or(&one.id).to_owned();
    match filler {
        Some(one) if declining::knows_whose(one) => Ok(()),
        one => Err(Box::new(refusing::whose_untold(
            &one.map_or_else(|| declining::SERVICE.to_owned(), named),
        ))),
    }
}

/// Have each service that holds a key minted for it at `candidate`'s server let go of it.
///
/// # Errors
///
/// The refusal naming the first that could not be told to.
pub(super) async fn let_go(ctx: &Ctx, candidate: &Candidate) -> Result<(), Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|why| Box::new(why.problem()))?;
    let fillers = crate::app::targets::fillers_here(ctx, &manifest);
    for app in MINTED_FOR {
        let let_go = match *app {
            GATE_APP => crate::seed::run::unrouted(ctx, &manifest.services, &fillers).await,
            DECLINE_APP => {
                let server = candidate.server.id();
                crate::seed::run::keyless(ctx, &manifest.services, &fillers, server).await
            }
            other => Err(format!("nothing says how {other} lets go of its key")),
        };
        let_go.map_err(|why| Box::new(refusing::not_let_go(app, &why)))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
