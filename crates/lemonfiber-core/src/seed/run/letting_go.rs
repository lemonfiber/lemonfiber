//! The services that hold a key minted for them at the media server, told to let go of it as another
//! server comes in its place.

use super::gate::{curator_routes, holds, kept_tokens};
use super::Ctx;
use crate::app::gating;
use crate::app::invite::declining;
use crate::wiring::{Fillers, Holder};

/// Hand the request gate its routes without the media server's, where it holds one.
///
/// # Errors
///
/// Why it could not be told.
pub(crate) async fn unrouted(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    fillers: &Fillers,
) -> Result<(), String> {
    if !gating::runs(services, fillers) || !gating::may_hold(fillers, Holder::Stack) {
        return Ok(());
    }
    let gate = gating::asked(ctx, fillers)
        .await
        .ok_or_else(|| UNASKED.to_owned())?;
    let admitted = gate
        .admitted()
        .await
        .map_err(|failure| failure.to_string())?;
    let routes = kept_tokens(curator_routes(ctx, fillers, &admitted), &admitted);
    if holds(&admitted, &routes) {
        return Ok(());
    }
    gate.admit(&routes)
        .await
        .map_err(|failure| failure.to_string())
}

/// Hand the decline service a key that opens nothing, where it holds one of the media server
/// `server`.
///
/// # Errors
///
/// Why it could not be told.
pub(crate) async fn keyless(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    fillers: &Fillers,
    server: &str,
) -> Result<(), String> {
    let acts_there = crate::app::targets::declined_server(fillers)
        .is_some_and(|one| one.id() == server && declining::may_hold(fillers, &one.filler));
    if declining::service(services).is_none() || !acts_there {
        return Ok(());
    }
    let decline = declining::asked(ctx, fillers)
        .await
        .ok_or_else(|| UNASKED.to_owned())?;
    let held = decline
        .held()
        .await
        .map_err(|failure| failure.to_string())?;
    let Some(held) = held else {
        return Ok(());
    };
    let nothing = crate::secret::generate(ctx.seams.random.as_ref())
        .ok_or_else(|| "this computer gave nothing random to hand it".to_owned())?;
    decline
        .hold(&nothing, &held.pins, None)
        .await
        .map_err(|failure| failure.to_string())
}

/// Said of a service that is not reached over its contract.
const UNASKED: &str = "it cannot be asked over its contract";
