//! Parsing of `plugin.toml`, and the two vocabularies a plugin is written against.
//! See spec `20-architecture/contracts/plugin-manifest.md`.
//!
//! This crate is deliberately inert, as `lemonfiber-manifest` is: it reads a
//! manifest into types, refuses one it cannot read, and holds the published sets a
//! manifest names things from. Deciding what to *do* with a plugin belongs to
//! `lemonfiber-core`, which is what lets both be tested with no Docker, no terminal
//! and no configuration. The one thing it runs is [`conformance`]: the judge, over
//! the recordings a plugin's source holds, for that plugin's own tests.
//!
//! The three artefacts this crate is the source of are generated from these types
//! rather than written beside them — the schema from [`Manifest`], the capability
//! vocabulary from [`vocabulary`], the extension points from [`extension`] — so a
//! shape that changes without its artefact changing with it fails the build.

pub mod addressing;
pub mod claiming;
pub mod conformance;
mod conforming;
mod declining;
mod error;
pub mod extension;
pub mod offering;
pub mod pointing;
pub mod refusing;
mod schema;
pub mod seeding;
pub mod standing_in;
pub mod varying;
pub mod vocabulary;

pub use conforming::Violation;
pub use declining::declined;
pub use error::Failure;
pub use refusing::{
    claims_for_nobody, names_a_header_by_substitution, names_a_path_not_plain, outside, refusals,
    uninstallable, MEDIA_SERVERS,
};
pub use schema::{
    Ask, Bind, BuiltOn, Capture, Claim, ClaimProbe, Condition, Contribution, Criticality,
    Declaration, Declared, Entry, Expect, Expected, ExpectedKind, Health, HealthKind, Input,
    Manifest, On, Origin, Override, Pair, Plugin, Proof, Reach, Recipe, Request, Requires, Retry,
    Run, Schedule, Secret, Service, Shape, Step, StepCall, Wiring, ALL_WAITING, CALL_DEADLINE,
    CONFIGURATION, HEADER, LARGEST_ANSWER, LONGEST_ARG, LONGEST_WAIT, MOST_ARGS, MOST_RETRIES,
    NAMED_HEADERS, RUN, RUN_TIMEOUT,
};

/// The manifest schema version this crate prefers.
pub const SCHEMA_VERSION: u32 = 1;

/// Every schema version this crate can read.
///
/// A plugin generation is supported until it is deprecated by announcement and then
/// removed, never merely by being overtaken — which is where this parts company with
/// the stack manifest's window of the current generation and one predecessor. A fork's
/// maintainer is one person actively tracking a release cycle; a plugin ecosystem is
/// mostly authors who are not watching, and a plugin that was finished is not
/// abandoned. Deleting the long tail of the catalogue at every second bump is not
/// experienced as "this plugin is old" but as "my media server stopped".
pub const SUPPORTED_SCHEMA_VERSIONS: &[u32] = &[SCHEMA_VERSION];

/// Whether a manifest declaring schema `version` can be read by this crate.
///
/// Refusal is loud and names both versions rather than guessing at a layout whose
/// meaning may have shifted. A manifest parsed into the wrong shape fails later and
/// somewhere unrelated, as a confusing failure to install.
#[must_use]
pub fn is_compatible(version: u32) -> bool {
    SUPPORTED_SCHEMA_VERSIONS.contains(&version)
}

#[cfg(test)]
mod tests;
