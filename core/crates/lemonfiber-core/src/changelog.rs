//! What each release changed, as the record the release pipeline wrote.
//!
//! An operator deciding whether to move asks what changed, and until now the only
//! place that was answered was a release page on a forge. A machine with no route
//! out could not reach it, and a machine with one had to be told where to look. So
//! the record travels with the binary: it is generated from the commits that made
//! each release, committed as an artefact, and compiled in.
//!
//! **It is files per release, written once at the release's tag**, which is what
//! makes a generated artefact safe to commit: the release and its entries, and the
//! index of the requirements they cite, whole or in numbered parts. A pull request
//! adds commits to the trunk and moves nothing here; the next tag adds files. A
//! release taken back or a requirement withdrawn after its files were written is said
//! by the next release's file, and reading the directory folds it back over what it
//! names.
//!
//! That also creates the one thing this has to be careful about. A kept file can
//! stop describing what shipped, in two directions. Between a tag and the refresh
//! that follows it the record is *behind* — a release exists whose notes are not
//! written yet — which is ordinary and is said rather than hidden. A record naming
//! a release this build could not have shipped in is the other direction, and it is
//! a contradiction rather than a lag: something is wrong with the file or with the
//! build, nobody can say which, and a changelog that cannot be trusted is worse
//! than none because it teaches an operator not to read it. So it is flagged, and
//! it is never called current.
//!
//! Nothing here reaches the network or the filesystem. The record is a string in
//! the binary, so the whole of what a surface shows is decided in a test.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::migration::version::{among_versions, Standing};

/// Where the generated record is kept, relative to the workspace root: a directory
/// holding, per release, `<version>.json` and its index, `<version>.requirements.json`
/// or `<version>.requirements.<n>.json` from 1.
pub const RECORD_DIR: &str = "reference/changelog";

/// What a release's index file is named, between its version and `.json`.
const INDEX: &str = ".requirements";

/// The record this build carries: every file in that directory, by name, as the
/// build script found them.
const CARRIED: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/carried.rs"));

/// Whether the record describes what this build could have shipped.
///
/// The three the specification names, and the distinction between the last two is
/// the one worth keeping: being behind the tags is a lag, and contradicting them is
/// a fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "ChangelogState")]
pub enum State {
    /// The record holds this build's release, and claims nothing later.
    Current,
    /// This build's release has no notes yet, which is where a tag leaves things.
    Pending,
    /// The record and what this build could have shipped disagree.
    Stale,
}

/// One requirement, and every release that shipped something citing it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
pub struct Requirement {
    /// The feature it belongs to, in words.
    pub feature: String,
    /// Where it is defined, unless it has since been withdrawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Whether it was withdrawn after it shipped.
    #[serde(default)]
    pub withdrawn: bool,
    /// Every version that shipped something citing it, newest first.
    pub shipped_in: Vec<String>,
}

/// One change, as a reader meets it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
pub struct Entry {
    /// What changed, in the words it was written in.
    pub summary: String,
    /// The requirements it served, which are the link rather than the headline.
    pub requirements: Vec<String>,
    /// Where it was reviewed, where it was reviewed anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

/// The entries of one kind, under the name an operator reads them by.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
pub struct Group {
    /// What this group of changes is: new, fixed, faster, or maintenance.
    pub title: String,
    /// The changes, in the order they were made.
    pub entries: Vec<Entry>,
}

/// One release, and everything the record holds about it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
pub struct Release {
    /// The version, without the tag's leading letter.
    pub version: String,
    /// The tag it was cut from.
    pub tag: String,
    /// The day it was published, where the record of it says.
    #[serde(default)]
    pub released_on: Option<String>,
    /// What it set out to deliver, in the words the version was staged under.
    #[serde(default)]
    pub delivers: Option<String>,
    /// The version this one patched, where it is a patch.
    #[serde(default)]
    pub patches: Option<String>,
    /// The version whose goals this tag carried, where that is not its own.
    #[serde(default)]
    pub carried: Option<String>,
    /// Why it was withdrawn, where it was.
    #[serde(default)]
    pub withdrawn: Option<String>,
    /// Whether anything in it is a change an operator would notice.
    pub user_facing: bool,
    /// What somebody has to do or avoid because of it, a paragraph each, in the order its
    /// commits were made.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<String>,
    /// The changes, gathered by what kind of change each is.
    pub groups: Vec<Group>,
}

/// One release as a listing shows it: everything but what it changed.
///
/// Kept apart from [`Release`] rather than being it with the entries left out,
/// because the two are read for different things. A listing answers which releases
/// there have been and which of them was taken back; only the one being read needs
/// to carry every line of what it changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "ReleaseSummary")]
pub struct Summary {
    /// The version.
    pub version: String,
    /// The day it was published, where the record of it says.
    pub released_on: Option<String>,
    /// What it set out to deliver.
    pub delivers: Option<String>,
    /// The version this one patched, where it is a patch.
    pub patches: Option<String>,
    /// Why it was withdrawn, where it was.
    pub withdrawn: Option<String>,
    /// Whether anything in it is a change an operator would notice.
    pub user_facing: bool,
}

impl From<&Release> for Summary {
    fn from(release: &Release) -> Self {
        Self {
            version: release.version.clone(),
            released_on: release.released_on.clone(),
            delivers: release.delivers.clone(),
            patches: release.patches.clone(),
            withdrawn: release.withdrawn.clone(),
            user_facing: release.user_facing,
        }
    }
}

/// Every release, and every requirement any of them shipped something for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The releases, newest first.
    pub releases: Vec<Release>,
    /// What each cited requirement is, and which releases carried it.
    pub requirements: BTreeMap<String, Requirement>,
}

/// One release's file, as it was written at the release's tag, with its index.
#[derive(Debug, Deserialize)]
struct Kept {
    /// The release itself.
    #[serde(flatten)]
    release: Release,
    /// What each requirement the release cites was when its index was written.
    #[serde(skip)]
    requirements: BTreeMap<String, Cited>,
    /// An index held inside the release's own file, which is kept apart.
    #[serde(default, rename = "requirements")]
    held_inside: Option<serde::de::IgnoredAny>,
    /// Earlier releases taken back since their own files were written, with why.
    #[serde(default)]
    withdraws: BTreeMap<String, String>,
    /// Requirements withdrawn since the files citing them were written.
    #[serde(default)]
    withdrawn_requirements: Vec<String>,
}

/// A requirement as the release citing it recorded it.
#[derive(Debug, Deserialize)]
struct Cited {
    /// The feature it belongs to, in words.
    feature: String,
    /// Where it is defined, unless it was withdrawn.
    #[serde(default)]
    url: Option<String>,
    /// Whether it was withdrawn when the file was written.
    #[serde(default)]
    withdrawn: bool,
}

impl Record {
    /// The record this build carries, or nothing where it cannot be read.
    ///
    /// Nothing rather than a typed failure, and deliberately: the files are generated
    /// and compiled in, so an unreadable one is a defect in this build rather than
    /// something an operator did or can act on. What the surfaces do with it is say
    /// so — the state below becomes [`State::Stale`], which is the one answer that
    /// is safe when what shipped cannot be established.
    #[must_use]
    pub fn carried() -> Option<Self> {
        Self::read(CARRIED)
    }

    /// The record a directory's files describe, given as each file's name and text,
    /// or nothing where they describe none.
    ///
    /// Nothing where there is no file, where one is neither a release nor a release's
    /// index, where one is named for a version other than the release it holds, where
    /// a release holds its index inside or has none, whole or in two or more parts
    /// numbered from 1, and where an index belongs to no release: each is a directory
    /// that cannot say what shipped.
    #[must_use]
    pub fn read(files: &[(&str, &str)]) -> Option<Self> {
        let mut releases: Vec<(Vec<u64>, Kept)> = Vec::new();
        let mut indexes: BTreeMap<String, BTreeMap<u64, BTreeMap<String, Cited>>> = BTreeMap::new();
        for (name, text) in files {
            let stem = name.strip_suffix(".json")?;
            match stem.split_once(INDEX) {
                None => {
                    let one: Kept = serde_json::from_str(text).ok()?;
                    let named = stem == one.release.version && one.held_inside.is_none();
                    releases.push((named.then(|| numbered(stem)).flatten()?, one));
                }
                Some((version, part)) => {
                    let part = match part.strip_prefix('.') {
                        None if part.is_empty() => 0,
                        Some(number) if !number.starts_with('0') => number.parse().ok()?,
                        _ => return None,
                    };
                    let cited = serde_json::from_str(text).ok()?;
                    let parts = indexes.entry(version.to_owned()).or_default();
                    parts.insert(part, cited).is_none().then_some(())?;
                }
            }
        }
        for (_, one) in &mut releases {
            let parts = indexes.remove(&one.release.version)?;
            one.requirements = whole(parts)?;
        }
        if !indexes.is_empty() {
            return None;
        }
        releases.sort_by(|(older, _), (newer, _)| newer.cmp(older));
        (!releases.is_empty()).then(|| folded(releases.into_iter().map(|(_, one)| one).collect()))
    }

    /// The release of one version, where the record holds it.
    #[must_use]
    pub fn release(&self, version: &str) -> Option<&Release> {
        self.releases.iter().find(|one| one.version == version)
    }
}

/// A release's index read back as one from its parts: the one unnumbered, or two or
/// more numbered from 1 with none missing and no requirement in two.
fn whole(parts: BTreeMap<u64, BTreeMap<String, Cited>>) -> Option<BTreeMap<String, Cited>> {
    let numbers: Vec<u64> = parts.keys().copied().collect();
    let in_parts = numbers.len() > 1
        && numbers
            .iter()
            .copied()
            .zip(1..)
            .all(|(at, from)| at == from);
    (numbers == [0] || in_parts).then_some(())?;
    let mut index = BTreeMap::new();
    for (identifier, cited) in parts.into_values().flatten() {
        index.insert(identifier, cited).is_none().then_some(())?;
    }
    Some(index)
}

/// A release's version as the numbers it is, so 0.10.0 sorts after 0.2.0.
fn numbered(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

/// The releases, newest first, with what later files said folded back over them,
/// and every requirement they cite.
///
/// A requirement takes its feature and page from the newest release citing it, and
/// its releases from the entries that cite it, so neither is stored to disagree.
fn folded(kept: Vec<Kept>) -> Record {
    let mut withdraws: BTreeMap<String, String> = BTreeMap::new();
    let mut gone: Vec<String> = Vec::new();
    let mut requirements: BTreeMap<String, Requirement> = BTreeMap::new();
    for one in &kept {
        withdraws.extend(one.withdraws.clone());
        gone.extend(one.withdrawn_requirements.iter().cloned());
        for (identifier, cited) in &one.requirements {
            requirements
                .entry(identifier.clone())
                .or_insert_with(|| Requirement {
                    feature: cited.feature.clone(),
                    url: cited.url.clone(),
                    withdrawn: cited.withdrawn,
                    shipped_in: Vec::new(),
                });
        }
    }
    let releases: Vec<Release> = kept
        .into_iter()
        .map(|one| {
            let mut release = one.release;
            if release.withdrawn.is_none() {
                release.withdrawn = withdraws.get(&release.version).cloned();
            }
            release
        })
        .collect();
    for release in &releases {
        for identifier in release
            .groups
            .iter()
            .flat_map(|group| &group.entries)
            .flat_map(|entry| &entry.requirements)
        {
            if let Some(requirement) = requirements.get_mut(identifier) {
                requirement.shipped_in.push(release.version.clone());
            }
        }
    }
    for (identifier, requirement) in &mut requirements {
        requirement.shipped_in.dedup();
        requirement.withdrawn |= gone.contains(identifier);
        requirement.url = requirement.url.take().filter(|_| !requirement.withdrawn);
    }
    Record {
        releases,
        requirements,
    }
}

/// What a surface shows about the record, given the version asking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Notes {
    /// Whether the record describes what this build could have shipped.
    pub state: State,
    /// What the running version changed, where the record holds its release.
    pub running: Option<Release>,
    /// Every release the record holds, newest first.
    pub releases: Vec<Summary>,
    /// What each requirement the running release cites is, and where it is defined.
    pub requirements: BTreeMap<String, Requirement>,
}

impl Notes {
    /// What a record already in hand says to a build of `running`.
    #[must_use]
    pub fn told(record: Option<&Record>, running: &str) -> Self {
        let Some(record) = record else {
            return Self::unread();
        };
        let release = record.release(running);
        Self {
            state: state(record, running),
            running: release.cloned(),
            releases: record.releases.iter().map(Summary::from).collect(),
            requirements: cited(record, release),
        }
    }

    /// What a surface is told where there is no record to read at all.
    ///
    /// Stale rather than empty and current, because "nothing could be read" and
    /// "nothing has been released" are different answers and only one of them is
    /// safe to show as up to date.
    #[must_use]
    pub fn unread() -> Self {
        Self {
            state: State::Stale,
            running: None,
            releases: Vec::new(),
            requirements: BTreeMap::new(),
        }
    }
}

/// What the record says to a build of this version.
#[must_use]
pub fn notes(running: &str) -> Notes {
    Notes::told(Record::carried().as_ref(), running)
}

/// Where the record stands against the version reading it.
///
/// A release later than the one asking cannot have shipped with it, and a version
/// pair that cannot be ordered leaves the question unanswerable — both are refused
/// the word "current", because the one thing this must never do is present a record
/// that contradicts what went out as though it agreed.
fn state(record: &Record, running: &str) -> State {
    for release in &record.releases {
        match among_versions(&release.version, running) {
            Standing::Later | Standing::Untellable => return State::Stale,
            Standing::Earlier | Standing::Same => {}
        }
    }
    if record.release(running).is_some() {
        State::Current
    } else {
        State::Pending
    }
}

/// The requirements one release's entries name, and nothing else.
///
/// The whole index is every requirement this project has ever shipped something
/// for. What a reader of one release needs is the handful its own entries cite, and
/// carrying the rest would put a quarter of a megabyte on every read of it.
fn cited(record: &Record, release: Option<&Release>) -> BTreeMap<String, Requirement> {
    let mut held = BTreeMap::new();
    let Some(release) = release else {
        return held;
    };
    for group in &release.groups {
        for entry in &group.entries {
            for identifier in &entry.requirements {
                if let Some(requirement) = record.requirements.get(identifier) {
                    held.insert(identifier.clone(), requirement.clone());
                }
            }
        }
    }
    held
}

#[cfg(test)]
mod tests;
