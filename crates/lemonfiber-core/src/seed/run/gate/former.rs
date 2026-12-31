//! Keys filed under the gate's name that no gate holds any more: at a media server no gate
//! routes, and at one the gate was routed to before another took its place.

use std::sync::Arc;

use lemonfiber_contract::capabilities::media::serve;

use super::super::Ctx;
use super::{minted, settled, CONNECTION};
use crate::app::keeping_out::{made, set_up, stopped, turn::turn};
use crate::app::targets::MediaServer;
use crate::app_keys::GATE_APP;
use crate::seed::{State, Wiring};

/// Every key filed under the gate's name in `server`, revoked: no gate routes the server,
/// or the one filling `request.gate` may not be handed its credentials, so nothing holds
/// them. Where the server does not list them, that is said beside a gate that runs.
pub(super) async fn withheld(ctx: &Ctx, server: &MediaServer, gating: bool) -> Option<Wiring> {
    let client = server.administering(ctx).await?;
    match client.filed_as(GATE_APP).await {
        Ok(filed) => {
            let of = (server, GATE_APP);
            minted::retired(ctx, client.as_ref(), of, CONNECTION, &filed).await
        }
        Err(failure) => gating.then(|| {
            settled(State::Failed {
                detail: format!(
                    "{} did not list the keys filed as {GATE_APP}: {failure}. One left there \
                     opens it until lemonfiber seed revokes it",
                    server.name()
                ),
            })
        }),
    }
}

/// Every key filed under the gate's name at a media server lemonfiber set up other than
/// `now`, the one signed in through, revoked: nothing presents it there any more. Where such
/// a server does not list them and may hold one, that is said with what to do.
pub(in crate::seed::run) async fn seed_former_keys(
    ctx: &Ctx,
    fillers: &crate::wiring::Fillers,
    now: Option<&MediaServer>,
) -> Vec<Wiring> {
    let mut wirings = Vec::new();
    for server in set_up(ctx, fillers) {
        if now.is_some_and(|now| now.id() == server.id()) {
            continue;
        }
        let connection = format!("The request gate's former key at {}", server.name());
        let _turn = match turn(ctx).await {
            Ok(turn) => turn,
            Err(reason) => {
                wirings.push(Wiring::settled(connection, State::Skipped { reason }));
                continue;
            }
        };
        if let Some((client, filed)) = filed(ctx, &server).await {
            let of = (&server, GATE_APP);
            wirings.extend(minted::retired(ctx, client.as_ref(), of, &connection, &filed).await);
        } else if made::kept(ctx).may_hold(server.id(), GATE_APP) {
            let state = unlisted(&server, stopped(fillers, &server));
            wirings.push(Wiring::settled(connection, state));
        }
    }
    wirings
}

/// The keys `server` lists under the gate's name, with the server as its administrator;
/// nothing where it does not list them.
async fn filed(ctx: &Ctx, server: &MediaServer) -> Option<(Arc<dyn serve::Fills>, Vec<String>)> {
    let client = server.administering(ctx).await?;
    let keys = client.filed_as(GATE_APP).await.ok()?;
    Some((client, keys))
}

/// `server`, which does not list its keys, may hold one made for the gate that nothing uses:
/// settled where it is `stopped`, since nothing can use the key there while it is.
fn unlisted(server: &MediaServer, stopped: bool) -> State {
    let name = server.name();
    if stopped {
        return State::Unmatched {
            reason: format!(
                "{name} is stopped, since another media server was chosen in its place, and may \
                 hold a key lemonfiber made there for the request gate, which nothing uses any \
                 more. Once {name} runs again, run lemonfiber seed, which revokes it"
            ),
        };
    }
    State::Skipped {
        reason: format!(
            "{name} did not list its keys, and may hold one lemonfiber made there for the \
             request gate, which nothing uses any more and which opens {name} still. Run \
             lemonfiber seed once {name} answers, which revokes it"
        ),
    }
}
