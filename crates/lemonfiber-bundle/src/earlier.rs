//! What the bundle of each earlier release pinned, read from the list a build commits and
//! held to its rules, with every copy withdrawn from it.
//!
//! The list is generated from the bundle at each released tag. What is held here is that it
//! can be read, names each copy once, and that a withdrawal names one of them.

use std::collections::BTreeSet;

use serde::Deserialize;

use crate::{DIGEST_PREFIX, Pin, Refused, Stage};

/// One copy of a plugin that the bundle of an earlier release pinned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Earlier {
    /// The plugin's id.
    pub id: String,
    /// The SHA-256 of its manifest, in lower-case hexadecimal, as the core records an
    /// installed manifest's.
    pub manifest: String,
    /// The digest of its tree, written `sha256:<64 hex>`.
    pub tree: String,
    /// The newest release that pinned it.
    pub release: String,
    /// Why it is not trusted any more, where it was withdrawn.
    pub withdrawn: Option<String>,
}

/// The committed list, as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Listed {
    /// Every copy.
    #[serde(default)]
    copy: Vec<Copied>,
}

/// One copy, as the list names it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Copied {
    /// The plugin's id.
    id: String,
    /// The digest of its manifest, written `sha256:<64 hex>`.
    manifest: String,
    /// The digest of its tree, written `sha256:<64 hex>`.
    tree: String,
    /// Every release that pinned it, oldest first.
    releases: Vec<String>,
}

/// The committed withdrawals, as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Withdrawals {
    /// Every copy withdrawn.
    #[serde(default)]
    withdrawn: Vec<Withdrawal>,
}

/// One copy withdrawn, by its plugin and a release that pinned it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Withdrawal {
    /// The plugin's id.
    id: String,
    /// A release that pinned it.
    release: String,
    /// Why it is not trusted any more.
    reason: String,
}

/// Every copy `listed` names of a plugin `pins` installs or offers, but the copies `pins`
/// themselves name, each withdrawn where `withdrawn` names it.
///
/// # Errors
///
/// [`Refused::Earlier`] where either is not TOML of its shape, where a digest is malformed,
/// a copy is named twice or by no release, and where a withdrawal names no copy, gives no
/// reason or names a copy `pins` name.
pub fn earlier(listed: &str, withdrawn: &str, pins: &[Pin]) -> Result<Vec<Earlier>, Refused> {
    let listed: Listed = read(listed)?;
    let withdrawals: Withdrawals = read(withdrawn)?;
    let mut said = shaped(&listed);
    said.extend(
        withdrawals
            .withdrawn
            .iter()
            .filter_map(|one| misnamed(one, &listed, pins)),
    );
    if !said.is_empty() {
        return Err(Refused::Earlier(said));
    }
    Ok(listed
        .copy
        .iter()
        .filter(|copy| {
            pins.iter()
                .any(|pin| pin.id == copy.id && pin.stage != Some(Stage::Assembled))
        })
        .filter(|copy| !is_pinned(copy, pins))
        .map(|copy| Earlier {
            id: copy.id.clone(),
            manifest: bare(&copy.manifest).to_owned(),
            tree: copy.tree.clone(),
            release: copy.releases.last().cloned().unwrap_or_default(),
            withdrawn: withdrawals
                .withdrawn
                .iter()
                .find(|one| one.names(copy))
                .map(|one| one.reason.trim().to_owned()),
        })
        .collect())
}

/// `text` as `T`, or the refusal saying why it is not.
fn read<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, Refused> {
    toml::from_str(text).map_err(|why| Refused::Earlier(vec![why.to_string()]))
}

impl Withdrawal {
    /// Whether this withdraws `copy`.
    fn names(&self, copy: &Copied) -> bool {
        self.id == copy.id && copy.releases.contains(&self.release)
    }
}

/// Whether one of `pins` names `copy`.
fn is_pinned(copy: &Copied, pins: &[Pin]) -> bool {
    pins.iter().any(|pin| {
        pin.id == copy.id
            && pin.manifest == copy.manifest
            && pin.tree.as_deref() == Some(copy.tree.as_str())
    })
}

/// What is wrong with the list on its own.
fn shaped(listed: &Listed) -> Vec<String> {
    let mut said = Vec::new();
    let mut seen = BTreeSet::new();
    for copy in &listed.copy {
        if !is_digest(&copy.manifest) || !is_digest(&copy.tree) {
            said.push(format!("{} is named by what is no digest", copy.id));
        }
        if copy.releases.is_empty() {
            said.push(format!("{} is named by no release", copy.id));
        }
        if !seen.insert((&copy.id, &copy.manifest, &copy.tree)) {
            said.push(format!("one copy of {} is named twice", copy.id));
        }
    }
    said
}

/// What is wrong with the withdrawal `one`, where something is.
fn misnamed(one: &Withdrawal, listed: &Listed, pins: &[Pin]) -> Option<String> {
    let whose = format!("the withdrawal of {} from {}", one.id, one.release);
    let Some(copy) = listed.copy.iter().find(|copy| one.names(copy)) else {
        return Some(format!("{whose} names no copy a release pinned"));
    };
    if one.reason.trim().is_empty() {
        return Some(format!("{whose} gives no reason"));
    }
    is_pinned(copy, pins).then(|| format!("{whose} names the copy this build pins"))
}

/// `digest` without what it starts with.
fn bare(digest: &str) -> &str {
    digest.strip_prefix(DIGEST_PREFIX).unwrap_or(digest)
}

/// Whether `written` is `sha256:` and 64 lower-case hexadecimal digits.
fn is_digest(written: &str) -> bool {
    written.strip_prefix(DIGEST_PREFIX).is_some_and(|hex| {
        hex.len() == 64
            && hex
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    })
}

#[cfg(test)]
mod tests;
