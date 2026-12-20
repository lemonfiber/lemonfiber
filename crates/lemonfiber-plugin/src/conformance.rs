//! A plugin's conformance recordings, judged from its own tests by the one judge
//! `lemonfiber plugin conform`, every install and the core's build read.

use std::fmt::Display;
use std::path::Path;

use lemonfiber_conformance::Verdict;

use crate::Manifest;

/// Each case of a contract the adapters of the plugin whose source is at `root` speak
/// that its recordings do not pass, and each file beneath them that answers no case, as
/// `contract/case — verdict`; why, where its manifest cannot be read; nothing where every
/// case passes.
///
/// It drives the judge on a runtime of its own, so a plugin's test calls it from a test
/// that runs on none:
/// `assert_eq!(lemonfiber_plugin::conformance::unpassed(env!("CARGO_MANIFEST_DIR")), Vec::<String>::new())`.
#[must_use]
pub fn unpassed(root: impl AsRef<Path>) -> Vec<String> {
    judged(root.as_ref()).unwrap_or_else(|why| vec![why])
}

/// Each case [`unpassed`] names, or why the plugin at `root` could not be judged.
fn judged(root: &Path) -> Result<Vec<String>, String> {
    let at = root.join(lemonfiber_bundle::MANIFEST);
    let text = std::fs::read_to_string(&at).map_err(|why| unreadable(&at, &why))?;
    let manifest = Manifest::from_toml(&text).map_err(|why| unreadable(&at, &why))?;
    let published = lemonfiber_contract::capabilities::all();
    let cases = lemonfiber_conformance::judged_now(root, &manifest.speakers(), &published)
        .map_err(|unmade| format!("the judge could not be run: {unmade}"))?;
    Ok(cases
        .iter()
        .filter(|judged| judged.verdict != Verdict::Passed)
        .map(ToString::to_string)
        .collect())
}

/// Why the manifest at `at` could not be read.
fn unreadable(at: &Path, why: &dyn Display) -> String {
    format!("{} could not be read: {why}", at.display())
}

#[cfg(test)]
mod tests;
