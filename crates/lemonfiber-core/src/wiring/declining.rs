//! The link from the service that takes invitations back to the media server it acts on.
//!
//! The stack can name one server only, and the household can move to another. So the link is
//! read from who fills what: it goes to the server that holds the household's accounts, whichever
//! that is, and to no other.

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::invite::decline;
use lemonfiber_manifest::{Manifest, Wiring};

use crate::app::invite::declining::SERVICE;
use crate::plugin::Installed;
use crate::plugin::first_party::FirstParty;

use super::settling::{answering, held_for, plugins_ask, stack_ask};
use super::{Chosen, Reaches, Wired};
use crate::origin::Origin;

/// Why the link is to a service rather than to a capability.
const WHY: &str = "It acts on the media server that holds the household's accounts, in that \
                   server's own API and with a key of its own there, so it follows whichever \
                   server that is.";

/// Which media server the service acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ActsOn {
    /// This one, by its id.
    Server(String),
    /// None it can share a network with: the accounts are held outside the stack, or either of
    /// the two is a stranger's service.
    None,
    /// Not settled: no service holds the accounts, or several might.
    Unsettled,
}

/// The media server the service that fills `invite.decline` acts on.
pub(super) fn acts_on(
    manifest: &Manifest,
    (installed, trusted): (&[Installed], &[FirstParty]),
    chosen: &Chosen,
) -> ActsOn {
    let filler = |capability: &str| {
        let ask = stack_ask(capability);
        let asked = plugins_ask(manifest, crate::PRODUCT, &ask);
        let parts = (installed, trusted);
        let held = held_for(manifest, parts, &ask);
        let (services, _) = answering(manifest, parts, (&asked, &held), &ask, chosen);
        <[String; 1]>::try_from(services).ok()
    };
    let Some([accounts]) = filler(source::CAPABILITY) else {
        return ActsOn::Unsettled;
    };
    let ours = |plugin: &str| trusted.iter().any(|one| one.plugin == plugin);
    let is_declining = filler(decline::CAPABILITY).is_some_and(|[declining]| declining == SERVICE);
    let brought = installed.iter().find_map(|one| {
        let placed = one
            .services
            .iter()
            .find(|placed| placed.service == accounts)?;
        Some((one, placed))
    });
    match brought {
        _ if !is_declining => ActsOn::None,
        Some((one, placed)) if !ours(&one.plugin) || placed.fields.accounts_at.is_some() => {
            ActsOn::None
        }
        Some((_, placed)) => ActsOn::Server(placed.fronts.clone().unwrap_or(accounts)),
        None => ActsOn::Server(accounts),
    }
}

impl ActsOn {
    /// Whether `wiring` is the stack's own line for this link, which counts only while nothing
    /// settles which server that is.
    pub(super) fn stands_for(&self, wiring: &Wiring) -> bool {
        *self != Self::Unsettled && wiring.by == SERVICE && wiring.to.is_some()
    }

    /// The link itself, where there is a server to reach.
    pub(super) fn linked(self) -> Option<Wired> {
        let Self::Server(service) = self else {
            return None;
        };
        Some(Wired {
            by: SERVICE.to_owned(),
            origin: Origin::Bundled,
            reaches: Reaches::ByName {
                service,
                why: WHY.to_owned(),
            },
        })
    }
}
