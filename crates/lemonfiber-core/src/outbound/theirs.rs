//! The requests the stack's own services make, attributed to them.
//!
//! An indexer query is the indexer aggregator asking an indexer. A poster is a curator
//! asking a metadata provider. A peer connection is the torrent client being a torrent
//! client. Counting any of those as lemonfiber's would overstate what this product does —
//! and leaving them out would understate what running the stack does, which is the thing an
//! operator is actually deciding about.
//!
//! **The stack is what says so.** A service declares where it reaches and what it
//! asks for in its own manifest entry, and that is what the inventory carries. So
//! adding a service to a Compose project is a change to that project and to nothing
//! here, and the prose describing nineteen services versions with the nineteen
//! services rather than with this binary.
//!
//! It was not always so, and what it replaced is worth stating, because the thing it
//! was defending is real. This file used to carry the prose itself — a table keyed by
//! service id, held against the stack by a set-equality test in both directions, so a
//! service arriving in the stack turned this crate red until somebody edited Rust.
//! That is the one thing adding a service to a Compose project must never cost. But
//! an inventory of what leaves a machine is only honest if a service cannot arrive in
//! it unlisted, and that is what the test bought.
//!
//! Both, now, and from the stack alone. A service the stack describes is described. A
//! service nothing describes is carried into the inventory saying lemonfiber has no
//! record of what it reaches, which is the truth and is neither a guess nor a silent
//! omission. And the shipped stack is held to describing all of its own: the test
//! below fails the build rather than the operator, because the pairing of this binary
//! with the stack it embeds is decided here and not by somebody's machine.
//!
//! What a second copy here would cost is not hypothetical. The table outlived its
//! last reader by one release and had already drifted from the manifest in the one
//! entry nobody happened to reread — which is what a duplicate does when only one of
//! the two is the one anything consults.

use super::Elsewhere;
use lemonfiber_manifest::container::inside::ON;
use lemonfiber_manifest::container::Network;
use lemonfiber_manifest::Service;

/// Where an unrecorded service is said to reach, which is the one thing that can
/// honestly be said about it.
///
/// A sentence rather than an empty string, because empty already means *nothing
/// leaves this machine* in this report and the two are opposite claims.
const UNKNOWN: &str = "not known to lemonfiber";

/// What is said about a service this build ships no record for.
const NO_RECORD: &str = "This service is not one lemonfiber knows, so nothing here can say \
                         where it reaches or what it asks for. It is listed because leaving \
                         it out would make this inventory read as complete while it was \
                         short. Its own documentation, and the Compose file that declares \
                         it, are what answer this.";

/// What the services in this stack reach, in the order the stack declares them.
///
/// Every service declared, whether or not it describes itself. One that does not is
/// carried anyway and reported as undescribed: never dropped, and never rendered as
/// reaching nothing.
pub(super) fn elsewhere(
    services: &[Service],
    recorded: &dyn Fn(&str) -> Option<String>,
) -> Vec<Elsewhere> {
    services
        .iter()
        .map(|service| {
            said(
                &service.id,
                service.reaches.as_deref(),
                service.asks_for.as_deref(),
                held_by(service.network.as_ref(), recorded),
                crate::origin::Origin::Bundled,
            )
        })
        .collect()
}

/// The setting holding the service declaring `network` inside the stack, where one does and
/// `recorded` reads it as on.
fn held_by<'a>(
    network: Option<&'a Network>,
    recorded: &dyn Fn(&str) -> Option<String>,
) -> Option<&'a str> {
    let network = network?;
    let decided = network.internal.decided()?;
    crate::fence::inside(&network.internal, recorded).then_some(decided.setting.as_str())
}

/// What a service says about itself, or the admission that nothing describes it; that it
/// reaches nothing outside the stack where the setting `held_by` holds it inside.
///
/// Both halves or neither, which the manifest's own validation holds it to: half an
/// answer here would attribute a purpose to a service the same report says goes
/// nowhere, so it is treated as the silence it is. A stack service's own entry is the
/// only source for it, because it is the one that travels with the stack — a fork
/// describes its own services, and a service added to the stack needs no release of
/// this binary to be described.
///
/// The admission is reached by a service an operator's own stack declares and says
/// nothing about. For the stack this binary embeds it is reached by nothing at all,
/// which is a property of that stack rather than of this function, and the test below
/// is what keeps it one.
fn said(
    service: &str,
    reaches: Option<&str>,
    asks_for: Option<&str>,
    held_by: Option<&str>,
    origin: crate::origin::Origin,
) -> Elsewhere {
    if let Some(setting) = held_by {
        return Elsewhere {
            service: service.to_owned(),
            destination: String::new(),
            purpose: format!("Nothing outside the stack, while {setting} is {ON}."),
            recorded: true,
            origin,
        };
    }
    let (destination, purpose, recorded) = match (reaches, asks_for) {
        (Some(destination), Some(purpose)) => (destination, purpose, true),
        _ => (UNKNOWN, NO_RECORD, false),
    };
    Elsewhere {
        service: service.to_owned(),
        destination: destination.to_owned(),
        purpose: purpose.to_owned(),
        recorded,
        origin,
    }
}

/// What installed plugins bring to this account as services of the stack: each of their
/// services, attributed to its plugin.
///
/// A plugin's service is listed as it says where it reaches and what it asks for, and
/// one that says nothing as one lemonfiber has no record of, for the reason an
/// undescribed bundled service is listed: leaving it out would make the account read as
/// complete while it was short.
pub(super) fn brought(
    installed: &[crate::plugin::Installed],
    recorded: &dyn Fn(&str) -> Option<String>,
) -> Vec<Elsewhere> {
    installed
        .iter()
        .flat_map(|one| {
            one.services.iter().map(|placed| {
                said(
                    &placed.service,
                    placed.reaches.as_deref(),
                    placed.asks_for.as_deref(),
                    held_by(placed.fields.network.as_ref(), recorded),
                    crate::origin::Origin::Plugin {
                        named: one.plugin.clone(),
                    },
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
