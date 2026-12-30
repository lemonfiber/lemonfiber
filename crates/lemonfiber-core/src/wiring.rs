//! What each of the stack's links comes to: what it asks for, and what fills it.
//!
//! [`crate::filling`] answers the question for one capability — one claimant fills it,
//! several is contested, none is unfilled. This is the other half: the stack declares
//! what reaches what, so there is something asking, and an answer about a capability
//! nobody wants is an answer nobody needed.
//!
//! Which is the whole reason a link is written down at all. A link that lived in an
//! ordering edge, a Compose variable and a service id in this crate's own source named
//! a service three times and said what it was for nowhere — so nothing could report
//! that an ask had gone unanswered, nothing could be substituted without finding every
//! consumer, and a wiring kept to one service deliberately looked exactly like one
//! nobody had got round to converting.
//!
//! Three things in this system are called capabilities and this is about one of them:
//! what a *service* can do. The other two — what a manifest may require of lemonfiber,
//! and the kernel grants a container is given — are different sets with no name in
//! common.

pub use lemonfiber_manifest::container::Apis;
use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_manifest::Manifest;
use serde::Serialize;

use crate::error::codes::plugin::UNRECORDED;
use crate::error::codes::wire::{
    ALREADY_FILLS, CANNOT_FILL, CHOICE_UNWRITABLE, MEDIA_SHARED, NOTHING_ASKS, NO_SUCH_FILLER,
    UNREASONABLE, VPN_DECLINED,
};
use crate::error::Code;
use crate::instant::Instant;

mod apart;
mod carrying;
mod chosen;
mod curating;
mod entrusting;
mod fillers;
mod handing;
mod installing;
mod replacing;
pub(crate) mod run;
mod settling;

pub(crate) use apart::{apart, Apart};
pub use carrying::LeftBehind;
pub use chosen::{Chosen, REASON_MOST};
pub use entrusting::{Entrusted, Withheld, ENTRUSTED, INDEXER_KEY, USENET_LOGIN};
pub use fillers::{crosses, granted, Address, Ask, Filler, Fillers, Holder};
pub use installing::{asked_by, contested_by};
pub use replacing::replaced;
pub(crate) use settling::asked_by_the_core;
use settling::claimants;
pub use settling::{filled, settle, settle_trusting, unfilled};

/// Every code the wiring, or the record of what is installed, is refused with where
/// something it is read from cannot be read.
///
/// The stack's manifest and the record are what the wiring is settled over, so both
/// sets are here; the record's is the whole of what reading what is installed is
/// refused with for that reason. An empty listing says nothing is there, which is a
/// different sentence from *this could not be read*, so a client has to be able to
/// name each of these.
pub const UNREAD: [&[Code]; 2] = [&crate::stack::FAILURES, &[UNRECORDED]];

/// Every code a choice of what fills a capability is refused with, apart from the one
/// an answer to a moved reading is.
///
/// Listed so a client can name each one and read its status before it meets it.
pub const REFUSED: [Code; 8] = [
    NO_SUCH_FILLER,
    CANNOT_FILL,
    ALREADY_FILLS,
    NOTHING_ASKS,
    CHOICE_UNWRITABLE,
    UNREASONABLE,
    VPN_DECLINED,
    MEDIA_SHARED,
];

/// The setting holding which service the operator chose to fill a capability.
///
/// One setting rather than one per capability, because the set of capabilities is a
/// published artefact that grows and the set of settings is a list this build holds:
/// a key per capability would be a second enumeration to keep in step, and the one
/// thing certain about the first is that it will gain entries.
pub(crate) const FILLS_KEY: &str = "LEMONFIBER_FILLS";

/// The setting holding what the operator said about each choice, where they said
/// anything.
pub(crate) const FILLS_WHY_KEY: &str = "LEMONFIBER_FILLS_WHY";

/// Who settled a contest between claimants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Whose {
    /// The stack shipped the choice, in the file the operator can read.
    Stack,
    /// The operator chose, and the change is in the journal.
    Operator,
}

/// How an ask was settled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(tag = "settled", rename_all = "kebab-case")]
#[schemars(rename = "WiringSettled")]
pub enum Settled {
    /// One claimant, and nothing to settle.
    Outright,
    /// Every claimant, because the link asked for all of them rather than one.
    Each,
    /// Several claimants and the link asked for one. Refused until somebody chooses:
    /// install order, precedence and recency are each a way of being right most of
    /// the time, and the times they are wrong are somebody's stack answering to the
    /// wrong software.
    Contested {
        /// Every candidate, named, so a choice is made from a list.
        claimants: Vec<String>,
    },
    /// Several claimants, and a choice is recorded.
    Chosen {
        /// Who chose.
        whose: Whose,
        /// Why, where the chooser said.
        why: Option<String>,
        /// The ones not chosen, so the choice reads as a choice.
        over: Vec<String>,
    },
    /// Nothing claims it. What asked is named beside this, which is the point.
    Unfilled,
    /// The operator chose that nothing fills it.
    Declined {
        /// Every claimant passed over.
        over: Vec<String>,
    },
}

/// What one link reaches, and how that was settled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(tag = "how", rename_all = "kebab-case")]
pub enum Reaches {
    /// An ask for a capability.
    Asked {
        /// The capability asked for.
        capability: String,
        /// What the ask reaches — empty where nothing fills it or a contest stands.
        services: Vec<String>,
        /// How it was settled.
        settled: Settled,
        /// Where each service that claims it came from: this build's stack, or a
        /// named plugin.
        ///
        /// Every claimant rather than only what the ask reaches, because a contest
        /// reaches nothing and is exactly where an operator most needs to know which of
        /// the names in front of them is not the stack's.
        origins: BTreeMap<String, crate::origin::Origin>,
        /// The upstream's own API the ask talks in, or every API it talks in any of,
        /// where it reaches the upstream an adapter fronts rather than the adapter.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        native: Option<lemonfiber_manifest::container::Apis>,
        /// The medium the filler it reaches files, where the ask is narrowed to one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        files: Option<String>,
        /// The media the fillers it reaches file one of, where the ask is narrowed to those.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        media_types: Vec<String>,
    },
    /// A link deliberately kept to a named service, shown as the exception it is.
    ByName {
        /// The service named.
        service: String,
        /// Why it is by name.
        why: String,
    },
}

/// One of the stack's links, answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Wired {
    /// The service the link runs from — what asked — or `lemonfiber` where the core asks a
    /// capability over its contract that nothing the stack carries asks.
    pub by: String,
    /// Where the service that asked came from: this build's stack, or a named plugin.
    pub origin: crate::origin::Origin,
    /// What it reaches.
    pub reaches: Reaches,
}

/// An ask several services claim and nothing has chosen between, so it reaches
/// nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "WiringContest")]
pub struct Contest {
    /// The service that asked.
    pub by: String,
    /// What it asked for.
    pub capability: String,
    /// Every claimant, named — a plugin's with the plugin beside it.
    pub claimants: Vec<String>,
}

/// A capability something asks for and nothing fills, and what asked for it.
///
/// The pair rather than the name: a capability nothing fills is a fact about the
/// stack, and a capability *`seerr` asks for* and nothing fills is a thing somebody
/// can act on. Reporting the first and leaving the second to be worked out is the
/// obscure failure at the point of use this exists instead of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Unfilled {
    /// The service that asked.
    pub by: String,
    /// What it asked for.
    pub capability: String,
    /// The upstream's own API it asked in, or every API it asked in any of, where no
    /// upstream filling it declares one of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native: Option<lemonfiber_manifest::container::Apis>,
    /// The medium it asked a filler of, where nothing filling it files that medium.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<String>,
    /// The media it asked a filler of, where nothing filling it files one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media_types: Vec<String>,
}

impl Unfilled {
    /// The words naming the media an ask is narrowed to, following what it asks for; none
    /// where it is narrowed to none.
    #[must_use]
    pub fn filing(files: Option<&str>, media_types: &[String]) -> String {
        let media: Vec<&str> = files
            .into_iter()
            .chain(media_types.iter().map(String::as_str))
            .collect();
        if media.is_empty() {
            String::new()
        } else {
            format!(" filing {}", media.join(" or "))
        }
    }
}

impl std::fmt::Display for Unfilled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let filing = Self::filing(self.files.as_deref(), &self.media_types);
        match &self.native {
            Some(apis) => write!(
                f,
                "{} asks for {}{filing} in {api} and nothing filling it talks {api}",
                self.by,
                self.capability,
                api = apis.said()
            ),
            None => write!(
                f,
                "{} asks for {}{filing} and nothing fills it",
                self.by, self.capability
            ),
        }
    }
}

/// Why a substitution cannot be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// Nothing in this stack is called that.
    #[error("{0} is not a service in this stack")]
    NoSuchService(String),
    /// It is a service and it does not claim the capability, so filling it with this
    /// would be wiring everything that asked to something that cannot answer.
    #[error("{service} does not provide {capability}")]
    DoesNotProvide {
        /// The service named.
        service: String,
        /// What it was asked to fill.
        capability: String,
    },
    /// Nothing asks for it, so there is nothing for a choice to change.
    #[error("nothing in this stack asks for {0}")]
    NothingAsks(String),
    /// It already fills it, so there is nothing to record.
    #[error("{service} already fills {capability}")]
    AlreadyFills {
        /// The service named.
        service: String,
        /// What it already fills.
        capability: String,
    },
    /// Torrents run without a VPN, so nothing fills the capability, the egress guard,
    /// whatever is chosen.
    #[error("torrents run without a VPN, so nothing fills {0}")]
    VpnDeclined(String),
    /// Another curator files one of the chosen curator's media types and one it does not,
    /// so the chosen one can neither stand in for it nor run beside it.
    #[error("{other} files {} as {service} does, and {} besides", .both.join(", "), .only.join(", "))]
    SharesMedia {
        /// The curator chosen.
        service: String,
        /// The curator filing media both file and media only it files.
        other: String,
        /// The media types both file.
        both: Vec<String>,
        /// The media types only `other` files.
        only: Vec<String>,
    },
}

/// One service standing in for another, worked out before anything is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Substitution {
    /// The capability whose filler changes.
    pub capability: String,
    /// What fills it now, where anything does.
    pub was: Option<String>,
    /// What would fill it.
    pub now: String,
    /// Every service that asks for it, so the reach of the change is visible.
    pub asked_by: Vec<String>,
    /// What this would leave with nothing filling it, each naming what asked.
    ///
    /// The one thing an operator cannot find out afterwards. A service filling two
    /// capabilities is replaced for one of them, and the other stops being filled —
    /// which is a working stack becoming a broken one, on a change that reads as
    /// swapping like for like.
    pub leaves_unfilled: Vec<Unfilled>,
    /// Each kind of thing the part it stops holds that its replacement is not carried,
    /// read from what each contract declares its filler holds.
    pub leaves_behind: Vec<LeftBehind>,
    /// Each part the change takes out of its form, stopped with its configuration and
    /// data kept where they are.
    pub stops: Vec<String>,
    /// Each part the change brings back to its form, started again.
    pub starts: Vec<String>,
    /// The setting the change writes.
    pub setting: String,
    /// What the operator said about the choice, where they said anything.
    ///
    /// Read back as the choice's own `why` wherever the choice is read, and absent
    /// where nothing was said: nothing supplies a reason on the operator's behalf.
    pub why: Option<String>,
}

/// What substituting one service for another would come to, changing nothing.
///
/// Worked out in full before it is applied, because every answer here is only worth
/// having in advance: an operator told afterwards that something stopped being filled
/// has been told about a thing they can no longer choose.
///
/// # Errors
///
/// [`Refused`] where the capability is the egress guard and torrents run without a VPN,
/// where the named service is not one of this stack's — a bundled service or an
/// installed plugin's — does not provide the capability, already fills it, or where
/// nothing asks for it at all.
pub fn substitute(
    manifest: &Manifest,
    installed: &[crate::plugin::Installed],
    chosen: &Chosen,
    capability: &str,
    service: &str,
) -> Result<Substitution, Refused> {
    if chosen.declines(capability) {
        return Err(Refused::VpnDeclined(capability.to_owned()));
    }
    // A plugin's service is one of this stack's once it is installed, and choosing one
    // is how a contest a plugin made is settled in the plugin's favour.
    let brought = installed
        .iter()
        .flat_map(|one| one.services.iter())
        .any(|placed| placed.service == service);
    if !brought && !manifest.services.iter().any(|one| one.id == service) {
        return Err(Refused::NoSuchService(service.to_owned()));
    }
    let claiming: Vec<String> = claimants(
        manifest,
        installed,
        (capability, &[]),
        crate::plugin::first_party::TRUSTED,
    )
    .into_iter()
    .map(|one| one.service)
    .collect();
    if !claiming.iter().any(|one| one == service) {
        return Err(Refused::DoesNotProvide {
            service: service.to_owned(),
            capability: capability.to_owned(),
        });
    }
    if let Some(shared) = curating::straddling(manifest, installed, capability, service, &claiming)
    {
        return Err(Refused::SharesMedia {
            service: service.to_owned(),
            other: shared.service,
            both: shared.both,
            only: shared.only,
        });
    }

    let before = settle(manifest, installed, chosen);
    let asked_by: Vec<String> = before
        .iter()
        .filter(|one| asks_for(one, capability))
        .map(|one| one.by.clone())
        .collect();
    if asked_by.is_empty() {
        return Err(Refused::NothingAsks(capability.to_owned()));
    }

    let was = filled(&before, installed)
        .get(capability)
        .and_then(|held| match held.as_slice() {
            [only] => Some(only.clone()),
            _ => None,
        });
    if was.as_deref() == Some(service) {
        return Err(Refused::AlreadyFills {
            service: service.to_owned(),
            capability: capability.to_owned(),
        });
    }

    let setting = chosen.with(capability, service);
    let choosing = chosen.recorded(&setting);
    let after = settle(manifest, installed, &choosing);
    let out = replaced(manifest, installed, chosen);
    let left_out = replaced(manifest, installed, &choosing);
    let standing: BTreeSet<(String, String)> = unfilled(&before)
        .into_iter()
        .map(|one| (one.by, one.capability))
        .collect();

    let stops: Vec<String> = left_out
        .iter()
        .filter(|part| !out.contains(part))
        .cloned()
        .collect();
    let leaving: Vec<&str> =
        was.as_deref()
            .into_iter()
            .chain(stops.iter().map(String::as_str).filter(|part| {
                Some(*part) != was.as_deref() && claiming.iter().any(|one| one == part)
            }))
            .collect();
    let leaves_behind = carrying::left_by(manifest, installed, capability, &leaving, service);
    Ok(Substitution {
        capability: capability.to_owned(),
        was,
        now: service.to_owned(),
        asked_by,
        leaves_unfilled: unfilled(&after)
            .into_iter()
            .filter(|one| !standing.contains(&(one.by.clone(), one.capability.clone())))
            .collect(),
        stops,
        starts: out
            .iter()
            .filter(|part| !left_out.contains(part))
            .cloned()
            .collect(),
        leaves_behind,
        setting,
        why: None,
    })
}

/// The journal entry the reasons beside a substitution are recorded as.
///
/// Beside the entry for the choice, under the same operation and stamp, so the two
/// are one change in the history and go back together: a choice put back with the
/// reason for the newer one still beside it would read as the operator's words about
/// something they did not choose.
#[must_use]
pub fn recorded_why(
    substitution: &Substitution,
    previous: Option<&str>,
    current: Option<&str>,
    at: Instant,
) -> crate::journal::Change {
    crate::journal::Change {
        at,
        operation: OPERATION.to_owned(),
        target: substitution.capability.clone(),
        kind: crate::journal::Kind::Set {
            key: FILLS_WHY_KEY.to_owned(),
            previous: previous.map(str::to_owned),
            current: current.unwrap_or_default().to_owned(),
        },
    }
}

/// Whether this link is an ask for that capability.
pub(crate) fn asks_for(wired: &Wired, capability: &str) -> bool {
    matches!(&wired.reaches, Reaches::Asked { capability: asked, .. } if asked == capability)
}

/// The journal entry a substitution is recorded as.
///
/// A change to a setting, which is what it is: everything that asked reaches the new
/// service because the setting says so, and putting the setting back puts the wiring
/// back. Recorded through the same shape every other setting change uses, so it
/// appears in the history and unwinds with everything else rather than needing a
/// reversal of its own.
#[must_use]
pub fn recorded(
    substitution: &Substitution,
    previous: Option<&str>,
    at: Instant,
) -> crate::journal::Change {
    crate::journal::Change {
        at,
        operation: OPERATION.to_owned(),
        target: substitution.capability.clone(),
        kind: crate::journal::Kind::Set {
            key: FILLS_KEY.to_owned(),
            previous: previous.map(str::to_owned),
            current: substitution.setting.clone(),
        },
    }
}

/// The journal entries for each part a substitution stops or starts, put down before the
/// choice's own so that putting the run back restores the choice first and the parts
/// after it.
#[must_use]
pub fn parted(substitution: &Substitution, at: Instant) -> Vec<crate::journal::Change> {
    substitution
        .stops
        .iter()
        .map(|part| (part, false))
        .chain(substitution.starts.iter().map(|part| (part, true)))
        .map(|(part, running)| crate::journal::Change {
            at,
            operation: OPERATION.to_owned(),
            target: part.clone(),
            kind: crate::journal::Kind::Ran {
                service: part.clone(),
                running,
            },
        })
        .collect()
}

/// What the history calls a substitution.
pub const OPERATION: &str = "substitute";

#[cfg(test)]
mod tests;
