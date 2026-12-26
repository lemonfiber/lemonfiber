//! What a plugin author asks of a plugin's own source, answered with no stack.

use std::path::{Path, PathBuf};

use crate::error::codes::plugin::KEY_UNREADABLE;
use crate::error::{Code, Problem, Remedy, State};
use crate::model::Octets;
use crate::plugin::{Key, Recorder, Retaking, Ungenerated, Unreadable};

use super::{Ctx, Outcome};

/// Every code what an author asks is refused with.
pub const REFUSALS: [Code; 1] = [KEY_UNREADABLE];

/// What a published document is handed over as.
pub const PUBLISHED: &str = "application/json";

/// A document this build publishes for whoever writes a plugin, byte for byte as the
/// file it publishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Document {
    /// The schema a plugin's manifest is read against.
    Schema,
    /// The places a plugin may extend lemonfiber.
    Points,
    /// The capabilities a service can claim.
    Vocabulary,
}

/// What an author asks of the plugin whose source is at `path`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// What the source claims, held to what this build publishes.
    Claims {
        /// The plugin's directory, or the `plugin.toml` inside it.
        path: PathBuf,
    },
    /// What its conformance recordings come to against the contracts it speaks.
    Conform {
        /// The plugin's directory, or the `plugin.toml` inside it.
        path: PathBuf,
    },
    /// What anybody has said about the images it pins, verified against `keys`.
    Provenance {
        /// The plugin's directory, or the `plugin.toml` inside it.
        path: PathBuf,
        /// The PEM public keys a signature is verified against.
        keys: Vec<PathBuf>,
    },
    /// Each run proof, run and recorded.
    Record {
        /// The plugin's directory, or the `plugin.toml` inside it.
        path: PathBuf,
        /// Whether what is taken is written or held to what is there.
        taking: Retaking,
    },
    /// A document this build publishes.
    Published(Document),
}

/// Answer what an author asked.
///
/// # Errors
///
/// The [`Problem`] where there is no plugin at the path this build can read, or a key
/// named could not be read.
pub(crate) async fn answered(ctx: &Ctx, asked: Asked) -> Result<Outcome, Box<Problem>> {
    match asked {
        Asked::Claims { path } => crate::plugin::claimed(&path, ctx.seams.confined.as_ref())
            .map(Outcome::PluginClaims)
            .map_err(|why| unreadable(&why)),
        Asked::Conform { path } => crate::plugin::conformed(&path)
            .await
            .map(Outcome::PluginConformance)
            .map_err(|why| unreadable(&why)),
        Asked::Provenance { path, keys } => vouched(ctx, &path, &keys).await,
        Asked::Record { path, taking } => recorded(ctx, &path, &taking).await,
        Asked::Published(document) => published(document)
            .map(|octets| Outcome::Surfaced(super::surfacing::Answer::Octets(octets))),
    }
}

fn published(document: Document) -> Result<Octets, Box<Problem>> {
    handed(match document {
        Document::Schema => crate::plugin::schema().ok_or(Ungenerated::Unrenderable),
        Document::Points => crate::plugin::points().ok_or(Ungenerated::Unrenderable),
        Document::Vocabulary => crate::plugin::vocabulary(),
    })
}

fn handed(text: Result<String, Ungenerated>) -> Result<Octets, Box<Problem>> {
    let text = text.map_err(|why| unreadable(&Unreadable::Stack(why)))?;
    Ok(Octets {
        media_type: PUBLISHED,
        bytes: text.into_bytes(),
    })
}

/// What anybody has said about the images the plugin at `path` pins.
async fn vouched(ctx: &Ctx, path: &Path, keys: &[PathBuf]) -> Result<Outcome, Box<Problem>> {
    let manifest = crate::plugin::read(path).map_err(|why| unreadable(&why))?;
    let held = held_keys(ctx, keys).await?;
    let read = crate::plugin::vouched(&manifest, &held, ctx.seams.registry.as_ref()).await;
    Ok(Outcome::PluginProvenance(read))
}

/// Each run proof of the plugin at `path`, run and recorded.
async fn recorded(ctx: &Ctx, path: &Path, taking: &Retaking) -> Result<Outcome, Box<Problem>> {
    let recorder = Recorder {
        program: ctx.seams.program.as_ref(),
        serving: ctx.seams.serving.as_ref(),
        transport: ctx.seams.sessions.as_ref(),
        random: ctx.seams.random.as_ref(),
        taking,
        confined: ctx.seams.confined.as_ref(),
        patience: ctx.patience,
        fence: lemonfiber_bundled::FENCE,
        pull: ctx
            .settings
            .reaching
            .allows(crate::config::REACH_REGISTRY_KEY),
    };
    crate::plugin::record(path, recorder)
        .await
        .map(Outcome::PluginRecording)
        .map_err(|why| unreadable(&why))
}

/// Nothing at the path the author named is a plugin this build can read.
fn unreadable(why: &crate::plugin::Unreadable) -> Box<Problem> {
    Box::new(super::plugins::unreadable_source(why))
}

/// The keys an author named, read from the paths they gave.
async fn held_keys(ctx: &Ctx, paths: &[PathBuf]) -> Result<Vec<Key>, Box<Problem>> {
    let mut held = Vec::new();
    for path in paths {
        let named = path.display().to_string();
        let Some(text) = ctx.seams.filesystem.read(path).await else {
            return Err(Box::new(key_unreadable(&named, "it could not be read")));
        };
        let key = Key::from_pem(&named, &text)
            .map_err(|unusable| Box::new(key_unreadable(&named, &unusable.why)))?;
        held.push(key);
    }
    Ok(held)
}

/// A key the author named that could not be used, and why.
fn key_unreadable(named: &str, why: &str) -> Problem {
    Problem::new(
        KEY_UNREADABLE,
        format!("The key at {named} could not be used"),
        "Nothing was verified: an answer checked against fewer keys than were named would \
         call an image somebody signed unproven.",
        Remedy::new("Name a PEM public key on the P-256 curve with --key, or leave the key out"),
    )
    .in_state(State::Guided)
    .with_detail(why.to_owned())
}

#[cfg(test)]
mod tests;
