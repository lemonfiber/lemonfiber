//! Whether a plugin's adapters answer the contracts they speak, as the core reports it:
//! [`lemonfiber_conformance`]'s verdict on every case, beside the refusals the manifest
//! draws, which no recording can make up for.

use std::path::Path;

pub use lemonfiber_conformance::{Judged, Verdict as CaseVerdict};
pub(crate) use lemonfiber_conformance::{ASKED_WITH, RECORDINGS};
use lemonfiber_plugin::Violation;

use super::claimed::{sourced, Unreadable};
use crate::app::needing::{asked, Came};
use crate::doctor::BUNDLED_CHECKS;

/// What a plugin's recordings say about the contracts its adapters speak.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct Conformed {
    /// The plugin's id.
    pub id: String,
    /// Everything the manifest is refused for, which no recording can make up for.
    pub refusals: Vec<Violation>,
    /// Every case of every contract an adapter speaks, as its recording answered it.
    pub cases: Vec<Judged>,
    /// Each contract an adapter speaks, with the lowest minor the core asks of it: said of a
    /// plugin and failing none.
    pub asks: Vec<AskedOf>,
    /// Whether nothing is refused and every case passed.
    pub conforms: bool,
}

/// What the core asks of one contract an adapter speaks, beside what the adapter declares.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct AskedOf {
    /// The service speaking it.
    pub service: String,
    /// The contract, as `capability@major`.
    pub contract: String,
    /// The lowest minor the core asks for; absent where this build knows no such contract.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<u32>,
    /// The minor it declares, `0` where it names none.
    pub declared: u32,
    /// Whether it declares a lower minor than the core asks for.
    pub short: bool,
    /// Everything the core asks of this contract and goes on without here: an operation the
    /// service does not reach or states it does not offer, and a field left out for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<Without>,
}

/// An operation, or a field of one, the core goes on without.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct Without {
    /// The operation.
    pub operation: String,
    /// The field of it that is left out, where the operation is asked without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// The minor it came at.
    pub from: u32,
}

/// What the core asks of each contract `speaker` names, of those `published`.
fn asked_of(
    speaker: &lemonfiber_conformance::Speaker,
    published: &[lemonfiber_contract::Capability],
) -> Vec<AskedOf> {
    speaker
        .speaks
        .iter()
        .filter_map(|spoken| lemonfiber_contract::declared(spoken))
        .map(|one| {
            let contract = lemonfiber_contract::spoken(one.capability, one.major);
            let (least, without) = asked(one, speaker.offers.get(&contract));
            let asked = published
                .iter()
                .any(|known| known.name == one.capability && known.major == one.major)
                .then_some(least);
            AskedOf {
                service: speaker.service.clone(),
                contract,
                asked,
                declared: one.minor,
                short: asked.is_some_and(|asked| one.minor < asked),
                without: without
                    .into_iter()
                    .map(|needed| Without {
                        operation: needed.operation.to_owned(),
                        field: match needed.came {
                            Came::Spare(name) => Some(name.to_owned()),
                            Came::Whole | Came::Field(_) => None,
                        },
                        from: needed.from,
                    })
                    .collect(),
            }
        })
        .collect()
}

impl Conformed {
    /// Every case that did not pass.
    pub fn not_passed(&self) -> impl Iterator<Item = &Judged> {
        self.cases
            .iter()
            .filter(|one| one.verdict != CaseVerdict::Passed)
    }
}

/// What the plugin whose source is at this path conforms to, judged from its recordings.
///
/// # Errors
///
/// [`Unreadable`] where there is no manifest at the path, or this build cannot read it.
pub async fn conformed(path: &Path) -> Result<Conformed, Unreadable> {
    conformed_to(path, &lemonfiber_contract::capabilities::all()).await
}

/// What the plugin whose source is at this path conforms to of the contracts `published`.
async fn conformed_to(
    path: &Path,
    published: &[lemonfiber_contract::Capability],
) -> Result<Conformed, Unreadable> {
    let (root, manifest) = sourced(path)?;
    let mut refusals = lemonfiber_plugin::refusals(&manifest, BUNDLED_CHECKS);
    refusals.extend(super::seeding::unshippable(&manifest, &root));
    let speakers = manifest.speakers();
    let cases = lemonfiber_conformance::judged(&root, &speakers, published).await;
    let asks = speakers
        .iter()
        .flat_map(|speaker| asked_of(speaker, published))
        .collect();
    let conforms =
        refusals.is_empty() && cases.iter().all(|one| one.verdict == CaseVerdict::Passed);
    Ok(Conformed {
        id: manifest.plugin.id.clone(),
        refusals,
        cases,
        asks,
        conforms,
    })
}

#[cfg(test)]
mod tests;
