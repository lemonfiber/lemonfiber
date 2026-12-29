//! Whether a plugin's adapters answer the contracts they speak, as the core reports it:
//! [`lemonfiber_conformance`]'s verdict on every case, beside the refusals the manifest
//! draws, which no recording can make up for.

use std::path::Path;

pub use lemonfiber_conformance::{Judged, Verdict as CaseVerdict};
pub(crate) use lemonfiber_conformance::{ASKED_WITH, RECORDINGS};
use lemonfiber_plugin::Violation;

use super::claimed::{sourced, Unreadable};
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
    /// Whether nothing is refused and every case passed.
    pub conforms: bool,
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
    let cases = lemonfiber_conformance::judged(&root, &manifest.speakers(), published).await;
    let conforms =
        refusals.is_empty() && cases.iter().all(|one| one.verdict == CaseVerdict::Passed);
    Ok(Conformed {
        id: manifest.plugin.id.clone(),
        refusals,
        cases,
        conforms,
    })
}

#[cfg(test)]
mod tests;
