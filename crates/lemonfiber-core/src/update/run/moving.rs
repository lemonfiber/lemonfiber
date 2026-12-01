//! The moves in place a confirmed update takes: each part the bundle installs that the
//! stack still runs as its own service, moved through the plugin install path with the
//! confirmed update as its yes.
//!
//! The update's yes answers each move's own offer, and the approvals given beside it
//! answer what each move's install lists apart from that offer: a privileged shape a
//! service would take, a value it would carry somewhere else. A move whose install lists
//! an approval that was not given is not taken, and stays on offer naming each.

use lemonfiber_manifest::Manifest;
use schemars::JsonSchema;
use serde::Serialize;

use crate::app::plugins::{Consent, MoveOffered};
use crate::app::Ctx;

/// A move in place this run took, or tried to take and could not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(rename = "StackMoveTaken")]
pub struct Moved {
    /// The plugin the bundle installs.
    pub plugin: String,
    /// The stack's own service it took, or would have taken, the place of.
    pub service: String,
    /// Whether the plugin now runs in the service's place.
    pub taken: bool,
    /// Why it was not taken, where it was not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// One move on offer, with the name its install's reading goes by or why it could not be
/// read.
#[derive(Debug, Clone)]
pub(crate) struct Read {
    /// The move.
    pub(crate) offered: MoveOffered,
    /// The name of its install's offer, or why there is none.
    pub(crate) agreement: Result<String, String>,
    /// Every service its install has take a privileged shape.
    pub(crate) taking: Vec<crate::plugin::Taking>,
    /// Every approval its install's reading lists.
    pub(crate) approvals: Vec<String>,
}

/// Every move on offer against `manifest`, narrowed to `service` where one is named, each
/// with its install read.
pub(super) async fn read(ctx: &Ctx, manifest: &Manifest, service: Option<&str>) -> Vec<Read> {
    reading(
        ctx,
        crate::app::plugins::moving_in::on_offer(ctx, manifest)
            .await
            .into_iter()
            .filter(|one| service.is_none_or(|named| named == one.service))
            .collect(),
    )
    .await
}

/// Each of `offered`, with its install read.
pub(crate) async fn reading(ctx: &Ctx, offered: Vec<MoveOffered>) -> Vec<Read> {
    let mut read = Vec::new();
    for offered in offered {
        let installs = Box::pin(installing(ctx, &offered.plugin, Consent::default())).await;
        let (mut taking, mut approvals) = (Vec::new(), Vec::new());
        if let Some(install) = installs.as_ref().ok().and_then(|one| one.install.as_ref()) {
            taking = crate::plugin::taking(&install.would);
            approvals = install.would.asked(&taking);
        }
        let agreement = installs.map(|installs| installs.agreement.unwrap_or_default());
        read.push(Read {
            offered,
            agreement,
            taking,
            approvals,
        });
    }
    read
}

/// `offered`, each with what its install takes and lists to approve where `read` holds it.
pub(super) fn stated(offered: Vec<MoveOffered>, read: &[Read]) -> Vec<MoveOffered> {
    offered
        .into_iter()
        .map(|one| {
            match read
                .iter()
                .find(|reading| reading.offered.plugin == one.plugin)
            {
                Some(reading) => MoveOffered {
                    taking: reading.taking.clone(),
                    approvals: reading.approvals.clone(),
                    ..one
                },
                None => one,
            }
        })
        .collect()
}

/// Whether every approval `approved` gives is one a move `read` holds lists.
///
/// # Errors
///
/// Where one names nothing any of them lists.
pub(super) fn unstray(
    read: &[Read],
    approved: &[String],
) -> Result<(), Box<crate::error::Problem>> {
    let asked: Vec<(&str, &[String])> = read
        .iter()
        .map(|one| (one.offered.plugin.as_str(), one.approvals.as_slice()))
        .collect();
    crate::app::plugins::none_stray(&asked, approved)
}

/// The words each move adds to the update's offer: the plugin and its install's offer.
pub(super) fn words(read: &[Read]) -> Vec<String> {
    read.iter()
        .flat_map(|one| {
            [
                one.offered.plugin.clone(),
                one.agreement.clone().unwrap_or_default(),
            ]
        })
        .collect()
}

/// Take every move `read` holds, each answering its own install's offer and every
/// approval it lists where `approved` gives each, and otherwise left on offer naming
/// those it was not given.
pub(crate) async fn taken(ctx: &Ctx, read: &[Read], approved: &[String]) -> Vec<Moved> {
    let mut moved = Vec::new();
    for one in read {
        let missing: Vec<&str> = one
            .approvals
            .iter()
            .filter(|approval| !approved.contains(approval))
            .map(String::as_str)
            .collect();
        let outcome = match one.agreement.clone() {
            Ok(_) if !missing.is_empty() => Err(unapproved(&missing)),
            Ok(agreement) => Box::pin(installing(
                ctx,
                &one.offered.plugin,
                Consent {
                    agreement: Some(agreement),
                    approved: one.approvals.clone(),
                    ..Consent::default()
                },
            ))
            .await
            .and_then(|installs| held(installs.install)),
            Err(why) => Err(why),
        };
        moved.push(Moved {
            plugin: one.offered.plugin.clone(),
            service: one.offered.service.clone(),
            taken: outcome.is_ok(),
            why: outcome.err(),
        });
    }
    moved
}

/// Why a move whose install lists approvals that were not given was not taken.
fn unapproved(missing: &[&str]) -> String {
    format!(
        "its install asks for {}, approved apart from the offer, and it was not given",
        missing.join(", ")
    )
}

/// Why an install that answered with nothing to record was not taken.
const UNRECORDED: &str = "its install recorded nothing";

/// Whether `install` was recorded, or why not: each of its proofs that did not hold and
/// each check of the stack's it broke.
fn held(install: Option<Box<crate::plugin::Install>>) -> Result<(), String> {
    let install = match install {
        Some(install) if install.recorded => return Ok(()),
        Some(install) => *install,
        None => return Err(UNRECORDED.to_owned()),
    };
    let unheld: Vec<String> = install
        .proofs
        .into_iter()
        .filter(|proving| proving.came_to != Some(crate::plugin::Verdict::Passed))
        .map(|proving| proving.proof)
        .chain(
            install
                .verified
                .into_iter()
                .flat_map(|verified| verified.broke)
                .map(|broke| broke.now.check),
        )
        .collect();
    Err(format!(
        "its install was taken back over {}",
        unheld.join(", ")
    ))
}

/// Install `plugin` from the tree this build carries, answering `consent`.
async fn installing(
    ctx: &Ctx,
    plugin: &str,
    consent: Consent,
) -> Result<crate::plugin::Installs, String> {
    crate::app::plugins::from_this_build(ctx, plugin, consent)
        .await
        .map_err(|problem| problem.summary.clone())
}

#[cfg(test)]
mod tests;
