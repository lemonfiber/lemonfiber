//! The media server's cross-origin allow-list, held to the household front door's origin
//! and the console's, where the server takes more than one.
//!
//! Read and reconciled on every pass rather than written once, because the front
//! door's address is worked out from what this machine says about itself at the moment
//! of asking: a machine renamed, or an operator who chose another door or recorded
//! another address, moves the origin, and the list follows it the next time a pass
//! runs.
//!
//! The console is where a member plays a title in a browser, from the media server
//! behind the front door, so its origin is allowed beside the door's: as the run that
//! last served it wrote down. A server whose adapter speaks no list is held to the door's
//! origin alone.
//!
//! **Never empty.** The media server reads an empty list as every origin, so where there is no
//! front door address to name the list is left as it stands and the pass says so,
//! rather than writing the one value that opens it.

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::proxy::front;

use super::Ctx;
use crate::app::targets::MediaServer;
use crate::ports::service::Failure;
use crate::seed::{State, Wiring};
use crate::wiring::{Filler, Fillers};

/// What the report calls this connection.
fn connection(server: &MediaServer) -> String {
    format!(
        "{}'s cross-origin reads, from the front door only",
        server.name()
    )
}

/// Why nothing here works out the front door's origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Doorless {
    /// This machine publishes the door and has no address the household reaches.
    Unaddressed,
    /// The stack's proxy alone publishes the door, and none does.
    Unproxied,
}

impl Doorless {
    /// What gives the household an address for it.
    const fn fix(self) -> &'static str {
        match self {
            Self::Unaddressed => UNADDRESSED,
            Self::Unproxied => UNPROXIED,
        }
    }
}

/// What gives the household an address for a front door this machine publishes on a port.
const UNADDRESSED: &str = "Give this machine an address the household reaches, with lemonfiber \
                           settings set lan-host=<address>, then run seed again.";

/// What gives the household an address for a front door the stack's proxy alone publishes.
const UNPROXIED: &str = "Give the stack's proxy a domain whose addresses point at this machine, \
                         with lemonfiber settings set domain=<domain>, run the proxy with \
                         lemonfiber up proxy, then run seed again.";

/// Hold the media server's allow-list to the front door's origin, where the stack has a
/// media server.
pub(super) async fn seed_cors(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    fillers: &Fillers,
    server: Option<&MediaServer>,
) -> Option<Wiring> {
    let server = server?;
    // No administrator of this media server is recorded where lemonfiber did not set it
    // up, and a server lemonfiber holds no account on is not one it configures. A rehearsal before the first run finds none recorded
    // either, because the identity step mints it, so where that step would it says what
    // the run would write.
    let client = server.administering(ctx).await;
    let minting = server.would_mint(ctx);
    if client.is_none() && !minting {
        return None;
    }
    let origin = match front_door_origin(ctx, services, fillers).await {
        Ok(origin) => origin,
        Err(doorless) => {
            let contesting = fillers.contesting(front::CAPABILITY);
            return Some(
                if doorless == Doorless::Unproxied && !contesting.is_empty() {
                    unchosen(server, fillers, &contesting)
                } else {
                    undoored(server, client.as_deref(), doorless).await
                },
            );
        }
    };
    let mut wanted = vec![origin.clone()];
    wanted.extend(
        crate::companion::console_origin(ctx)
            .await
            .filter(|console| *console != origin),
    );
    let Some(client) = client else {
        return Some(Wiring::settled(
            connection(server),
            State::WouldWire {
                yours: None,
                ours: Some(listed(&wanted)),
            },
        ));
    };
    let state = match client.allowed_origins().await {
        Err(failure) => crate::seed::unreached(&failure),
        Ok(held) if alike(&held, &wanted) => State::AlreadyWired,
        Ok(held) if ctx.dry_run => State::WouldWire {
            yours: Some(listed(&held)),
            ours: Some(listed(&wanted)),
        },
        Ok(held) => allowed(client.as_ref(), &held, &wanted, &origin).await,
    };
    Some(Wiring::settled(connection(server), state))
}

/// The list left as it stands, unread, because each of `contesting` fronts the household's
/// services and nobody has chosen the one its front door is reached through.
fn unchosen(server: &MediaServer, fillers: &Fillers, contesting: &[&Filler]) -> Wiring {
    let called = |one: &Filler| fillers.behind(one).name.clone();
    let proxies = contesting
        .iter()
        .map(|one| called(one))
        .collect::<Vec<_>>()
        .join(" and ");
    let choices = contesting
        .iter()
        .map(|one| {
            format!(
                "lemonfiber wiring fill {} {} for {}",
                front::CAPABILITY,
                crate::shell::word(&one.id),
                called(one)
            )
        })
        .collect::<Vec<_>>()
        .join(", or ");
    let mut wiring = Wiring::settled(
        connection(server),
        State::Skipped {
            reason: "no proxy is chosen, so there is no front door address to name".to_owned(),
        },
    );
    wiring.escalate(
        format!(
            "{proxies} each front the household's services, and nobody has chosen between them. \
             Which origins {} answers was neither read nor changed.",
            server.name()
        ),
        format!("Choose one, with {choices}. Then run seed again."),
    );
    wiring
}

/// The list left as it stands, because the household's front door has no address to name,
/// with what `client` says of it where it is asked.
async fn undoored(
    server: &MediaServer,
    client: Option<&dyn serve::Fills>,
    doorless: Doorless,
) -> Wiring {
    let held = match client {
        Some(client) => client.allowed_origins().await.ok(),
        None => None,
    };
    let name = server.name();
    let mut wiring = Wiring::settled(
        connection(server),
        State::Skipped {
            reason: format!(
                "there is no front door address to name, and an empty list would let every \
                 origin read {name}"
            ),
        },
    );
    wiring.escalate(
        match held {
            None => format!("Which origins {name} answers could not be read."),
            Some(held) if held.is_empty() || held.iter().any(|one| one == EVERY) => {
                format!("{name} still answers a browser reading it from any origin.")
            }
            Some(held) => format!(
                "{name} answers a browser reading it from {}, which nothing holds to the front \
                 door now.",
                listed(&held)
            ),
        },
        doorless.fix().to_owned(),
    );
    wiring
}

/// Allow `wanted`, or the front door's `origin` alone where the server takes no list;
/// the server held `held` before.
async fn allowed(
    client: &dyn serve::Fills,
    held: &[String],
    wanted: &[String],
    origin: &str,
) -> State {
    match client.allow_origins(wanted).await {
        Ok(()) => State::Wired,
        Err(Failure::Unsupported { .. }) if held == [origin] => State::AlreadyWired,
        Err(Failure::Unsupported { .. }) => match client.allow_only(origin).await {
            Ok(()) => State::Wired,
            Err(failure) => crate::seed::unreached(&failure),
        },
        Err(failure) => crate::seed::unreached(&failure),
    }
}

/// Whether `held` names exactly the origins `wanted` does, in any order.
fn alike(held: &[String], wanted: &[String]) -> bool {
    held.len() == wanted.len() && wanted.iter().all(|one| held.contains(one))
}

/// The origin the household front door is reached at, where the door is the stack's
/// own, or what would give the household one where nothing here can work it out.
///
/// The door the operator chose, or the one the stack begins at, at the address the
/// household is handed for it — the same derivation every surface that shows the door
/// uses, so the list names what the household was told.
///
/// **Over the stack's own services and its first-party parts alone.** An origin on this
/// list may read the media server from a browser, and another plugin's page is a
/// stranger's code: such a plugin's service standing as the door, or named as it, is
/// never given that, and the list stays on the door the stack and its first-party parts
/// make. Nothing a stranger's service does as a door needs to read the media server from
/// a browser, so nothing is lost by it.
async fn front_door_origin(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    fillers: &Fillers,
) -> Result<String, Doorless> {
    let first_party: Vec<crate::plugin::Installed> = crate::app::plugins::read(ctx)
        .map(|register| {
            register
                .installed()
                .iter()
                .filter(|one| {
                    crate::plugin::first_party::holds(crate::plugin::first_party::TRUSTED, one)
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let candidates = crate::door::candidates(services, &first_party, fillers);
    let (_, door) = crate::door::chosen(&candidates, ctx.settings.front_door.as_deref());
    let (_, door) = door.ok_or(Doorless::Unaddressed)?;
    let named = ctx.site.name().await;
    crate::door::run::reached(door, &crate::door::run::place(ctx, named.as_deref()))
        .map(|address| address.url)
        .ok_or(match door.reached {
            crate::door::Reached::Port(_) | crate::door::Reached::Proxied { port: Some(_), .. } => {
                Doorless::Unaddressed
            }
            crate::door::Reached::Proxied { port: None, .. } => Doorless::Unproxied,
        })
}

/// What a list naming every origin holds.
const EVERY: &str = "*";

/// What an allow-list names, said as a reader would: every origin where it names none.
fn listed(held: &[String]) -> String {
    if held.is_empty() {
        "every origin".to_owned()
    } else {
        held.join(", ")
    }
}
