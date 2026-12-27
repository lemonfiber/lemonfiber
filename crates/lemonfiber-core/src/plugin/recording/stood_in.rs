//! What a recording gives a service in place of the operator's settings and secrets: for
//! each value only the operator holds, a constant reaching no third party or random bytes
//! made for that run alone, and for every other setting the default its manifest declares.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_manifest::container::{Constant, RecordedWith, Secret, Value};

use crate::plugin::installed::Placed;
use crate::ports::random::Random;
use crate::project::entry::{met, set};
use crate::settings::published_unset;

/// The step a recording names where its stand-ins could not be made.
pub(super) const STAND_INS: &str = "stand-ins";

/// Why a stand-in to be made for the run was not.
const UNMADE: &str = "no random bytes could be had for a stand-in";

/// Each stand-in made for one run, by the secret or the setting it stands in for.
#[derive(Debug, Default)]
pub(super) struct StandIns {
    /// Each secret stood in for, with what stands in for it.
    secrets: BTreeMap<String, String>,
    /// Each setting stood in for, with what stands in for it.
    settings: BTreeMap<String, String>,
    /// Each stand-in made for the run rather than declared, which every answer is
    /// scrubbed of.
    pub(super) made: Vec<String>,
}

impl StandIns {
    /// A stand-in for each of `secrets` that declares one.
    pub(super) fn of(secrets: &[Secret], random: &dyn Random) -> Result<Self, String> {
        let mut stand_ins = Self::default();
        for secret in secrets {
            if let Some(recorded) = &secret.recorded_with {
                let value = stand_ins.standing(recorded, random)?;
                stand_ins.secrets.insert(secret.id.clone(), value);
            }
        }
        Ok(stand_ins)
    }

    /// Each variable of `placed`'s environment that reads a setting, as `NAME=value`,
    /// written as an install writes it with each stand-in `placed` declares recorded and
    /// nothing else: the stand-in, or what the core publishes, or the default, or nothing
    /// where its needs are unmet.
    pub(super) fn settings(
        &mut self,
        placed: &Placed,
        random: &dyn Random,
    ) -> Result<Vec<String>, String> {
        let env = &placed.fields.env;
        for (setting, recorded) in declared(env) {
            if self.settings.contains_key(setting) {
                continue;
            }
            let value = self.standing(recorded, random)?;
            self.settings.insert(setting.to_owned(), value);
        }
        let given = |named: &str| {
            declared(env)
                .any(|(setting, _)| setting == named)
                .then(|| self.settings.get(named).cloned())
                .flatten()
                .or_else(|| published_unset(named).map(str::to_owned))
        };
        Ok(env
            .iter()
            .filter_map(|(name, value)| match value {
                Value::Setting(setting) => {
                    set(env, setting, &given).map(|value| format!("{name}={value}"))
                }
                Value::Constant(_) | Value::Url(_) | Value::Secret(_) => None,
            })
            .collect())
    }

    /// Each secret stood in for, with what stands in for it.
    pub(super) fn held(&self) -> impl Iterator<Item = (&str, &str)> {
        self.secrets
            .iter()
            .map(|(secret, value)| (secret.as_str(), value.as_str()))
    }

    /// What `recorded` stands in as for this run.
    fn standing(&mut self, recorded: &RecordedWith, random: &dyn Random) -> Result<String, String> {
        let value =
            crate::plugin::seeding::stand_in(random, recorded).ok_or_else(|| UNMADE.to_owned())?;
        if matches!(recorded, RecordedWith::Minted) {
            self.made.push(value.clone());
        }
        Ok(value)
    }
}

/// Each setting `env` declares a stand-in for, with the stand-in.
fn declared(env: &BTreeMap<String, Value>) -> impl Iterator<Item = (&str, &RecordedWith)> {
    env.values().filter_map(|value| match value {
        Value::Setting(setting) => setting
            .recorded_with
            .as_ref()
            .map(|recorded| (setting.setting.as_str(), recorded)),
        Value::Constant(_) | Value::Url(_) | Value::Secret(_) => None,
    })
}

/// What a recording gives the setting `named` in place of its default: the stand-in `env`
/// declares, as its manifest writes it, or what the core publishes.
fn given(env: &BTreeMap<String, Value>, named: &str) -> Option<String> {
    declared(env)
        .find(|(setting, _)| *setting == named)
        .map(|(_, recorded)| Constant::from(recorded.clone()).text())
        .or_else(|| published_unset(named).map(str::to_owned))
}

/// Whether `placed` is given the secret `id` of `secrets`: what it needs is met by the
/// stand-ins and the defaults `placed` declares.
pub(super) fn needed(placed: &Placed, secrets: &[Secret], id: &str) -> bool {
    let env = &placed.fields.env;
    secrets
        .iter()
        .find(|secret| secret.id == id)
        .is_none_or(|secret| met(env, &secret.needs, &|named| given(env, named)))
}

/// Each variable of `placed`'s environment a recording gives a stand-in, by name: none
/// holding a default, and none left out because its needs are unmet.
pub(super) fn named(placed: &Placed, secrets: &[Secret]) -> Vec<String> {
    let stood_in = |secret: &str| {
        secrets
            .iter()
            .any(|declared| declared.id == secret && declared.recorded_with.is_some())
    };
    let env = &placed.fields.env;
    let given = |named: &str| given(env, named);
    let stands = |named: &str| declared(env).any(|(setting, _)| setting == named);
    env.iter()
        .filter(|(_, value)| match value {
            Value::Setting(setting) => {
                stands(&setting.setting) && set(env, setting, &given).is_some()
            }
            Value::Secret(of) => stood_in(&of.secret) && needed(placed, secrets, &of.secret),
            Value::Constant(_) | Value::Url(_) => false,
        })
        .map(|(name, _)| name.clone())
        .collect()
}

/// Each variable a recording gives a stand-in in any container of a run, by name, in
/// order and once: those of `placed` and of each of `beside`.
pub(super) fn named_beside<'a>(
    placed: &Placed,
    secrets: &[Secret],
    beside: impl Iterator<Item = &'a Placed>,
) -> Vec<String> {
    named(placed, secrets)
        .into_iter()
        .chain(beside.flat_map(|one| named(one, secrets)))
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests;
