//! The settings somebody wrote into the environment file that lemonfiber reads from its settings
//! store alone, and what is said of them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::app::Ctx;
use crate::config::paths::{SECRETS, SETTINGS};
use crate::config::store;

use super::Settings;

/// A line of the environment file that is not in force.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PassedOver {
    /// The key it is written under.
    pub(crate) key: String,
    /// The name the settings store holds the setting as.
    name: String,
    /// What the line says.
    value: String,
}

impl PassedOver {
    /// That the line is not in force, and where the setting is read.
    pub(crate) fn said(&self) -> String {
        format!(
            "{} in the settings file is not in force: lemonfiber reads {} from its settings store \
             alone",
            self.key, self.name
        )
    }

    /// The command that sets it, which takes the value the line has in place of `<value>`.
    pub(crate) fn setting(&self) -> String {
        format!("lemonfiber settings set {}=<value>", self.name)
    }
}

/// Every line of the environment file for a setting the settings store holds, but for one that
/// says what the store holds.
pub(crate) fn passed_over(ctx: &Ctx) -> Vec<PassedOver> {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        return Vec::new();
    };
    let file = store::read(env).unwrap_or_default();
    let kept = Settings::at(&env.with_file_name(SETTINGS)).unwrap_or_default();
    let mut named = BTreeSet::new();
    file.keys()
        .into_iter()
        .filter(|key| named.insert(*key))
        .filter_map(|key| {
            let name = super::fences::setting_of(key)?;
            let value = file.get(key).filter(|value| !value.is_empty())?;
            (kept.value(name) != Some(value)).then(|| PassedOver {
                key: key.to_owned(),
                name: name.to_owned(),
                value: value.to_owned(),
            })
        })
        .collect()
}

/// What is said of each of those lines that nobody was told of yet. A rehearsal says it and
/// notes nothing, and one that could not be noted is said again.
pub(super) fn untold(ctx: &Ctx) -> Vec<String> {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        return Vec::new();
    };
    let lines = passed_over(ctx);
    let new = if ctx.dry_run {
        None
    } else {
        noted(ctx, env, &lines)
    };
    lines
        .iter()
        .filter(|one| new.as_ref().is_none_or(|new| new.contains(&one.key)))
        .map(|one| {
            format!(
                "{}. To use what the line says, run {} with that value. To leave the setting as \
                 it is, delete the line",
                one.said(),
                one.setting()
            )
        })
        .collect()
}

/// Note that somebody is told of `lines`, each by the keyed fingerprint of what it says, and
/// answer the keys nobody was told of before. Nothing where it could not be noted.
fn noted(ctx: &Ctx, env: &Path, lines: &[PassedOver]) -> Option<Vec<String>> {
    let telling = if lines.is_empty() {
        BTreeMap::new()
    } else {
        let random = ctx.seams.random.as_ref();
        let secrets = super::secrets::keyed_at(&env.with_file_name(SECRETS), random).ok()?;
        lines
            .iter()
            .map(|one| Some((one.key.clone(), secrets.keyed(&one.value)?)))
            .collect::<Option<_>>()?
    };
    super::store::told(&env.with_file_name(SETTINGS), &telling).ok()
}

#[cfg(test)]
mod tests;
