//! The address the media server trusts to name the client, held to the guarded front
//! door's.
//!
//! Behind the door every request reaches the media server from the door, so unless the
//! door is trusted to say who the client was, every client looks like one on the
//! household's own network. The server reads the list when it starts, so a pass that
//! changes it starts the server again, and one that finds it was not started again does.

use super::restarting::owed;
use super::Ctx;
use crate::app::targets::MediaServer;
use crate::ports::service::{Failure, Fronted};
use crate::seed::{State, Wiring};

/// What the report calls this connection.
fn connection(server: &MediaServer) -> String {
    format!(
        "{} told which clients are not on the household's network",
        server.name()
    )
}

/// Hold the media server to trusting the door alone, at `door`, where the project fixes
/// the door's address in front of a media server lemonfiber set up.
pub(super) async fn seed_proxies(
    ctx: &Ctx,
    door: Option<String>,
    server: Option<&MediaServer>,
) -> Option<Wiring> {
    let (server, door) = (server?, door?);
    let Some(client) = server.administering(ctx).await else {
        return ctx.dry_run.then(|| {
            Wiring::settled(
                connection(server),
                State::WouldWire {
                    yours: None,
                    ours: Some(door.clone()),
                },
            )
        });
    };
    let held = match client.known_proxies().await {
        Ok(held) => held,
        Err(failure) => {
            return Some(Wiring::settled(
                connection(server),
                crate::seed::unreached(&failure),
            ))
        }
    };
    let state = match owed::owes(ctx, server.id()) {
        Err(detail) => State::Failed { detail },
        Ok(false) if held == [door.as_str()] => State::AlreadyWired,
        Ok(_) if ctx.dry_run => State::WouldWire {
            yours: Some(held.join(", ")),
            ours: Some(door),
        },
        Ok(_) => told(ctx, server, client.as_ref(), &door).await,
    };
    Some(Wiring::settled(connection(server), state))
}

/// What telling `server` over `client` to trust `door` alone comes to, the restart it needs
/// noted first and let go of once it came through.
async fn told(ctx: &Ctx, server: &MediaServer, client: &dyn Fronted, door: &str) -> State {
    if let Err(detail) = owed::noted(ctx, server.id()) {
        return State::Failed { detail };
    }
    match trusted(client, door).await {
        Ok(()) => {
            owed::settled(ctx, server.id());
            State::Wired
        }
        Err(failure) => crate::seed::unreached(&failure),
    }
}

/// Trust `door` alone, start the server again so it reads what was written, and wait
/// until it answers again — every pass after this one talks to it, and a server that is
/// still starting would read as one that refuses.
async fn trusted(client: &dyn Fronted, door: &str) -> Result<(), Failure> {
    client.trust_only(door).await?;
    client.restart().await?;
    crate::patience::RESTART
        .until(|| client.known_proxies(), Result::is_ok)
        .await
        .map(|_| ())
}
