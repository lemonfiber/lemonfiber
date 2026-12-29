//! What standing one service in for another comes to, worked out before anything is written.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_manifest::Manifest;
use serde::Serialize;

use super::settling::claimants;
use super::{
    carrying, curating, filled, replaced, serving, settle, signing, unfilled, Along, Apart, Chosen,
    LeftBehind, Reaches, Unfilled, Wired,
};
use crate::plugin::Installed;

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
    /// A media server chosen would leave media the one filling the capability serves with
    /// nothing to serve them to the household.
    #[error("{service} does not serve {}, which {filler} does", .media.join(", "))]
    LeavesUnserved {
        /// The media server chosen.
        service: String,
        /// The one filling the capability now.
        filler: String,
        /// The media types left with nothing to serve them.
        media: Vec<String>,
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
    /// Each capability `now` fills from then on as well, in the same act.
    pub along: Vec<Along>,
    /// The two media servers the household watches and signs in through once it is made,
    /// where they are not one.
    pub apart: Option<Apart>,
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
    /// What people call the parts the change stops, each once whatever it is made of.
    pub stops_called: Vec<String>,
    /// What people call the parts the change starts again, each once whatever it is made of.
    pub starts_called: Vec<String>,
    /// The setting the change writes.
    pub setting: String,
    /// What the operator said about the choice, where they said anything.
    ///
    /// Read back as the choice's own `why` wherever the choice is read, and absent
    /// where nothing was said: nothing supplies a reason on the operator's behalf.
    pub why: Option<String>,
}

/// What people call `service`: the upstream it fronts, where it is an adapter, and otherwise
/// itself; its id where nothing here is called that.
pub(super) fn name(manifest: &Manifest, installed: &[Installed], service: &str) -> String {
    let brought = installed.iter().find_map(|one| {
        let placed = one
            .services
            .iter()
            .find(|placed| placed.service == service)?;
        Some(one.upstream_of(placed).unwrap_or(placed).called())
    });
    brought
        .or_else(|| {
            manifest
                .services
                .iter()
                .find(|one| one.id == service)
                .map(|one| one.name.as_str())
        })
        .unwrap_or(service)
        .to_owned()
}

/// What people call `parts`, each once, in their order.
fn called(manifest: &Manifest, installed: &[Installed], parts: &[String]) -> Vec<String> {
    let mut called: Vec<String> = Vec::new();
    for part in parts {
        let name = name(manifest, installed, part);
        if !called.contains(&name) {
            called.push(name);
        }
    }
    called
}

/// Every service claiming `capability`, where `service` is one of them and may be chosen
/// beside the others.
///
/// # Errors
///
/// [`Refused`] where `service` is no service of this stack's, does not provide the
/// capability, or is a curator another files some of its media beside.
fn claiming(
    manifest: &Manifest,
    installed: &[Installed],
    capability: &str,
    service: &str,
) -> Result<Vec<String>, Refused> {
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
    Ok(claiming)
}

/// Whether `service` may fill `capability` in the place of `filler`.
///
/// # Errors
///
/// [`Refused`] where a media server would leave media `filler` serves with nothing to serve
/// them to the household.
fn serving_on(
    manifest: &Manifest,
    installed: &[Installed],
    capability: &str,
    (service, filler): (&str, Option<&str>),
) -> Result<(), Refused> {
    let Some(filler) = filler.filter(|_| capability == serve::CAPABILITY) else {
        return Ok(());
    };
    let media = serving::unserved(manifest, installed, service, filler);
    if media.is_empty() {
        return Ok(());
    }
    Err(Refused::LeavesUnserved {
        service: service.to_owned(),
        filler: filler.to_owned(),
        media,
    })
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
/// installed plugin's — does not provide the capability, already fills it, where a media
/// server would leave media the one filling now serves with nothing to serve them, or where
/// nothing asks for it at all.
pub fn substitute(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
    capability: &str,
    service: &str,
) -> Result<Substitution, Refused> {
    if chosen.declines(capability) {
        return Err(Refused::VpnDeclined(capability.to_owned()));
    }
    let claiming = claiming(manifest, installed, capability, service)?;
    let before = settle(manifest, installed, chosen);
    let asked_by: Vec<String> = before
        .iter()
        .filter(|one| asks_for(one, capability))
        .map(|one| one.by.clone())
        .collect();
    if asked_by.is_empty() {
        return Err(Refused::NothingAsks(capability.to_owned()));
    }

    let was = signing::only(&filled(&before, installed), capability).map(str::to_owned);
    if was.as_deref() == Some(service) {
        return Err(Refused::AlreadyFills {
            service: service.to_owned(),
            capability: capability.to_owned(),
        });
    }
    serving_on(manifest, installed, capability, (service, was.as_deref()))?;

    let along = signing::along(
        (manifest, installed),
        &before,
        (capability, service, was.as_deref()),
    );
    let choosing = signing::choosing(chosen, (capability, service), &along);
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
    let starts: Vec<String> = out
        .iter()
        .filter(|part| !left_out.contains(part))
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
        along,
        apart: signing::apart((manifest, installed), &after, capability),
        leaves_unfilled: unfilled(&after)
            .into_iter()
            .filter(|one| !standing.contains(&(one.by.clone(), one.capability.clone())))
            .collect(),
        stops_called: called(manifest, installed, &stops),
        starts_called: called(manifest, installed, &starts),
        stops,
        starts,
        leaves_behind,
        setting: choosing.setting().unwrap_or_default(),
        why: None,
    })
}

/// Whether this link is an ask for that capability.
pub(super) fn asks_for(wired: &Wired, capability: &str) -> bool {
    matches!(&wired.reaches, Reaches::Asked { capability: asked, .. } if asked == capability)
}
