//! Everything that leaves this machine, why, and what stops if you refuse it.
//!
//! Two lists, and keeping them apart is most of the point. lemonfiber makes eleven requests
//! on its own account and they are enumerated here in full; the services in the stack make
//! a great many more, and those are **theirs** — an indexer query is the indexer aggregator
//! asking an indexer, a poster is a curator asking a metadata provider, and a peer
//! connection is the torrent client doing what a torrent client is. Counting those as
//! lemonfiber's would overstate what this product does; leaving them out entirely would
//! understate what running the stack does. So they are listed, and listed as somebody
//! else's.
//!
//! What makes this a surface rather than a comment is that an operator can read it.
//! A promise about network behaviour kept in a document is a promise; one an
//! operator can list, switch off one at a time, and be told the cost of switching
//! off is a property of the product.
//!
//! Where each entry goes is read from this machine as it is configured rather than
//! written down: the echo sources are the ones in force, the registries are the
//! ones the images in this stack name, and the indexer is wherever the operator
//! pointed it — with its query stripped, because an indexer authenticates by one.

pub(crate) mod behalf;
pub(crate) mod covers;
mod ours;
mod theirs;

use serde::Serialize;

use crate::config::Settings;
use lemonfiber_manifest::Service;

pub use ours::{
    switch, EVERY, GUIDE_SOURCE, NOTHING_CONFIGURED, POSTERS, PUSHBULLET, PUSHOVER, RELEASE_LIST,
};

/// One of the requests lemonfiber makes on its own account.
///
/// Fifteen, and the closed set is the claim. A sixteenth is a decision somebody makes by
/// adding a variant here and answering four questions about it, rather than one
/// that happens by somebody building a request.
///
/// The sixth is the one that carries somebody's words rather than a credential or a
/// name, and it was added deliberately and late: five of these prove or fetch
/// something and could say what travels in a phrase, and this one travels to a
/// person. What that costs is the same four answers as the rest, and one more thing
/// the others do not owe — it is the only entry whose destination is somebody else's
/// choice, so the list names the two services it can reach and the sender is handed
/// them rather than holding addresses of its own.
///
/// The seventh is the only one this program makes about *itself*, and the one most easily
/// left off a list of what this program reaches. What it costs to allow is the shortest
/// answer on the list: it carries nothing at all, so the only thing switching it off
/// keeps from anybody is the knowledge that a version came out.
///
/// The eighth goes where the operator points it and nowhere else: a plugin's git
/// source, named at install. It is the only entry whose destination nobody chose in
/// advance, which is why it is made only when somebody names one.
///
/// The ninth goes to one place this build names, and only when an operator installs a
/// plugin by name: the catalogue's newest release, for its index and the signature over
/// it.
///
/// The tenth is made for a member rather than for the operator: the poster of a title
/// their search found, from the one catalogue address this build names, so their client
/// draws it without ever being sent there.
///
/// The last four deliver alerts to the back-ends the operator added, one for each kind,
/// so each kind is switched off on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "OutboundReach")]
pub enum Reach {
    /// Fetching the service images the stack runs.
    Registry,
    /// Probing the source the community quality guides are synced from.
    Guides,
    /// Asking what public address this machine's traffic comes out of.
    Echo,
    /// Proving an indexer key against the indexer.
    Indexer,
    /// Proving a Usenet login against the provider.
    Usenet,
    /// Telling a household member the one thing the request service cannot carry.
    Household,
    /// Asking which version of lemonfiber itself has been released.
    Updates,
    /// Fetching a plugin from a git source the operator names.
    PluginSource,
    /// Reading the catalogue's index to resolve a plugin installed by name.
    Catalogue,
    /// Fetching the poster of a title a member's search found.
    Posters,
    /// Waking a phone that asked to be woken when this stack has something to say.
    Waking,
    /// Delivering an alert to an ntfy topic.
    Ntfy,
    /// Delivering an alert to a gotify server.
    Gotify,
    /// Posting an alert to a webhook.
    Webhook,
    /// Delivering an alert to an Apprise API.
    Apprise,
}

impl Reach {
    /// The name this request is asked about and switched off by.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Registry => "registry",
            Self::Guides => "guides",
            Self::Echo => "echo",
            Self::Indexer => "indexer",
            Self::Usenet => "usenet",
            Self::Household => "household",
            Self::Updates => "updates",
            Self::PluginSource => "plugin-source",
            Self::Catalogue => "catalogue",
            Self::Posters => "posters",
            Self::Waking => "waking",
            Self::Ntfy => "ntfy",
            Self::Gotify => "gotify",
            Self::Webhook => "webhook",
            Self::Apprise => "apprise",
        }
    }

    /// The request delivering to a back-end of `kind`, where it is one of these; a phone's
    /// push endpoint is woken.
    #[must_use]
    pub const fn delivering(kind: crate::model::BackendKind) -> Self {
        match kind {
            crate::model::BackendKind::Ntfy => Self::Ntfy,
            crate::model::BackendKind::Gotify => Self::Gotify,
            crate::model::BackendKind::Webhook => Self::Webhook,
            crate::model::BackendKind::Apprise => Self::Apprise,
            crate::model::BackendKind::Unifiedpush => Self::Waking,
        }
    }
}

/// What this machine has noted of where it reaches beyond its settings: each host a cover
/// was fetched from, and each back-end alerts are delivered to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Noted {
    /// Each host a cover was fetched from.
    pub covers: Vec<String>,
    /// Each back-end, by what it speaks and the address it is reached at.
    pub backends: Vec<(crate::model::BackendKind, String)>,
}

/// One request lemonfiber makes, where it goes, and what refusing it costs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Outbound {
    /// Which request this is.
    pub reach: Reach,
    /// Where it goes as this machine is configured. Empty where nothing is
    /// configured to reach, which is not the same as switched off.
    pub destination: Vec<String>,
    /// Why lemonfiber asks.
    pub purpose: String,
    /// Exactly what travels in the request.
    pub sends: String,
    /// Whether this machine's settings allow it.
    pub allowed: bool,
    /// The setting that switches it off.
    pub switch: String,
    /// What stops working once it is off.
    pub cost: String,
}

/// A request one of the stack's services makes, which is not lemonfiber's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Elsewhere {
    /// The service, by the id the stack declares it under.
    pub service: String,
    /// Where its requests go, in the terms an operator would recognise.
    ///
    /// Empty means it reaches nothing, which is an answer. It never means *and we
    /// do not know*: that is [`Self::recorded`], and the two must not be read as one
    /// — an unknown service rendered as an empty destination would be this product
    /// claiming nothing leaves the machine on the strength of having no idea.
    pub destination: String,
    /// What it asks for.
    pub purpose: String,
    /// Whether lemonfiber ships a record of what this service reaches.
    ///
    /// False for a service that arrived in the stack after this build was made, or
    /// from an operator's own fork. It is listed anyway, because the alternative —
    /// leaving it out — is a privacy inventory that is complete-looking and short,
    /// and a reader counting the services on their machine against the ones on this
    /// list is the reader this surface exists for.
    pub recorded: bool,
    /// Whose request it is: the stack's own, or an installed plugin's, named.
    ///
    /// A column in this account rather than an account of its own, because what leaves
    /// this machine is one question however many parties are asking it.
    pub origin: crate::origin::Origin,
}

/// A request lemonfiber makes on an installed plugin's behalf, attributed to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct OnBehalf {
    /// The plugin that declared it, by its id.
    pub plugin: String,
    /// Where it goes, as the plugin declared it.
    pub destination: String,
    /// Why it may be made.
    pub purpose: String,
    /// Whether this machine's settings allow it.
    pub allowed: bool,
    /// The setting that refuses it: `plugin.<id>.reach.<host>`.
    pub switch: String,
    /// What stops working once it is refused.
    pub cost: String,
}

/// A service of an installed plugin the operator lets reach lemonfiber itself from behind its
/// fence, which refuses it everything else: reach that stays on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "OutboundStaying")]
pub struct Staying {
    /// The plugin that brings the service, by its id.
    pub plugin: String,
    /// The service.
    pub service: String,
    /// What it reaches lemonfiber for.
    pub purpose: String,
    /// The command that ends it.
    pub revoke: String,
}

/// Everything that leaves this machine: lemonfiber's own requests, those it makes on an
/// installed plugin's behalf, and the stack's; and what reaches lemonfiber itself on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Leaving {
    /// Every request lemonfiber makes on its own account, in a fixed order.
    pub ours: Vec<Outbound>,
    /// Every request lemonfiber makes on an installed plugin's behalf.
    pub on_behalf: Vec<OnBehalf>,
    /// The requests made by services this stack runs, attributed to them.
    pub theirs: Vec<Elsewhere>,
    /// Each service the operator lets reach lemonfiber itself, which leaves this machine
    /// nowhere.
    pub staying: Vec<Staying>,
}

/// What leaves this machine, as it is configured and as the stack stands.
///
/// The services are taken from the manifest rather than from what is running,
/// because a service that is stopped still reaches the network the moment it is
/// started, and an operator deciding what they are comfortable with is deciding
/// about the stack rather than about this minute.
///
/// Every installed plugin is read from its record: each of its services is part of the
/// stack, and every destination its recipes declare outside it is lemonfiber's to send to
/// on its behalf, allowed unless the setting `recorded` reads for it refuses it.
#[must_use]
pub fn leaving(
    settings: &Settings,
    services: &[Service],
    installed: &[crate::plugin::Installed],
    noted: &Noted,
    recorded: &dyn Fn(&str) -> Option<String>,
) -> Leaving {
    let mut theirs = theirs::elsewhere(services);
    theirs.extend(theirs::brought(installed));
    Leaving {
        ours: EVERY
            .iter()
            .map(|reach| ours::outbound(*reach, settings, services, installed, noted))
            .collect(),
        on_behalf: behalf::declared(services, installed, recorded),
        theirs,
        staying: staying(installed),
    }
}

/// Each service of `installed` the operator lets reach lemonfiber from behind its fence.
fn staying(installed: &[crate::plugin::Installed]) -> Vec<Staying> {
    installed
        .iter()
        .flat_map(|one| {
            one.granted.iter().filter_map(|grant| {
                Some(Staying {
                    plugin: one.plugin.clone(),
                    service: grant.reaching()?.to_owned(),
                    purpose: format!(
                        "To {}, over {}. It stays on this machine: the service's fence lets it \
                         reach lemonfiber's one address and port, and nothing else.",
                        crate::plugin::purpose(&grant.serves),
                        grant.serves
                    ),
                    revoke: crate::plugin::revoke_command(&one.plugin, &grant.credential),
                })
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
