//! A plugin's conformance recordings, judged from its own tests by the one judge
//! `lemonfiber plugin conform`, every install and the core's build read.

use std::path::Path;

use lemonfiber_conformance::{judged_now, Verdict};

use crate::Manifest;

/// Each case of a contract the adapters of the plugin whose source is at `root` speak
/// that its recordings do not pass, and each file beneath them that answers no case, as
/// `contract/case — verdict`; why, where its manifest cannot be read; nothing where every
/// case passes.
///
/// It drives the judge on a runtime of its own, so a plugin's test calls it from a test
/// that runs on none:
/// `assert_eq!(unpassed(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))), Vec::<String>::new())`.
#[must_use]
pub fn unpassed(root: &Path) -> Vec<String> {
    let published = lemonfiber_contract::capabilities::all();
    match manifest(root).and_then(|manifest| {
        judged_now(root, &manifest.speakers(), &published).map_err(|unmade| unmade.to_string())
    }) {
        Ok(cases) => cases
            .iter()
            .filter(|judged| judged.verdict != Verdict::Passed)
            .map(ToString::to_string)
            .collect(),
        Err(why) => vec![why],
    }
}

/// The manifest of the plugin whose source is at `root`, or why it could not be read.
fn manifest(root: &Path) -> Result<Manifest, String> {
    let at = root.join(lemonfiber_bundle::MANIFEST);
    std::fs::read_to_string(&at)
        .map_err(|unread| unread.to_string())
        .and_then(|text| Manifest::from_toml(&text).map_err(|unread| unread.to_string()))
        .map_err(|why| format!("{} could not be read: {why}", at.display()))
}

#[cfg(test)]
mod tests;
