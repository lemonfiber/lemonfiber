//! The value each secret a recording's containers are given holds for the run: the one
//! already written for it, its stand-in, or one minted now in its declared shape, so
//! every file, environment and adapter naming it holds the same.

use std::collections::BTreeMap;
use std::path::Path;

use lemonfiber_manifest::container::{Secret, Value};

use super::stood_in::{needed, StandIns};
use crate::plugin::installed::Placed;
use crate::plugin::seeding::{shapes, Shapes, UNMINTED};
use crate::ports::random::Random;

/// What a run mints with: the randomness, each secret declared, and the shape it is
/// declared in.
pub(super) struct Minting<'a> {
    /// Where minted values come from.
    pub(super) random: &'a dyn Random,
    /// The plugin and the shape each secret it declares is minted in.
    pub(super) shapes: Shapes,
    /// Each secret the plugin declares.
    pub(super) declared: &'a [Secret],
}

impl<'a> Minting<'a> {
    /// Minting from `random` in the shapes the plugin at `root` declares its secrets
    /// `declared` in.
    pub(super) fn at(root: &Path, random: &'a dyn Random, declared: &'a [Secret]) -> Self {
        Self {
            random,
            shapes: shapes(root),
            declared,
        }
    }
}

/// Each secret `written` holds a value for, then each `stand_ins` stands in for that
/// nothing wrote, with its value.
pub(super) fn known<'a>(
    written: impl Iterator<Item = (&'a str, &'a str)>,
    stand_ins: &StandIns,
) -> BTreeMap<String, String> {
    let mut known: BTreeMap<String, String> = written
        .map(|(secret, value)| (secret.to_owned(), value.to_owned()))
        .collect();
    for (secret, value) in stand_ins.held() {
        known
            .entry(secret.to_owned())
            .or_insert_with(|| value.to_owned());
    }
    known
}

/// The value of `secret` for this run: the one already known for it, or one minted now
/// in its declared shape, kept in `secrets` and in `made`; nothing where it is declared
/// neither minted nor stood in for, as the running stack gives it none.
pub(super) fn valued(
    minting: &Minting<'_>,
    secrets: &mut BTreeMap<String, String>,
    secret: &str,
    made: &mut Vec<String>,
) -> Result<Option<String>, String> {
    if let Some(held) = secrets.get(secret) {
        return Ok(Some(held.clone()));
    }
    if !minting.shapes.mints(secret) {
        return Ok(None);
    }
    let fresh = minting
        .shapes
        .minted(minting.random, secret)
        .ok_or_else(|| UNMINTED.to_owned())?;
    made.push(fresh.clone());
    secrets.insert(secret.to_owned(), fresh.clone());
    Ok(Some(fresh))
}

/// Each variable of `placed`'s environment that names a secret holding a value for the run,
/// as `NAME=value`: none whose secret's needs the run leaves unmet.
pub(super) fn environment(
    minting: &Minting<'_>,
    secrets: &mut BTreeMap<String, String>,
    placed: &Placed,
    made: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    let mut env = Vec::new();
    for (name, value) in &placed.fields.env {
        if let Value::Secret(of) = value {
            if !needed(placed, minting.declared, &of.secret) {
                continue;
            }
            if let Some(value) = valued(minting, secrets, &of.secret, made)? {
                let value = match &of.within {
                    Some(within) => lemonfiber_manifest::container::within::written(within, &value),
                    None => value,
                };
                env.push(format!("{name}={value}"));
            }
        }
    }
    Ok(env)
}
