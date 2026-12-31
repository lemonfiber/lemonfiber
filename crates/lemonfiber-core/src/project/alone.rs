//! One service as it is started on its own, beside the project: the image and what the project
//! starts it with, with no network, no name and nothing it keeps.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::Value;
use lemonfiber_manifest::Manifest;

use super::entry::{granted, set, Unit, KEPT};
use super::{inputs, stack_unit, Reading};
use crate::plugin::{self, Installed};

/// What a service is started with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Alone {
    /// Its image, pinned.
    pub(crate) image: String,
    /// Each variable that is no secret, and its value.
    pub(crate) env: BTreeMap<String, String>,
    /// Each path it keeps something at, its configuration first.
    pub(crate) keeps: Vec<String>,
    /// The capabilities it is given back.
    pub(crate) cap_add: Vec<String>,
    /// Each device passed into it, as `host:container`.
    pub(crate) devices: Vec<String>,
    /// The arguments it is started with, where not its image's own.
    pub(crate) command: Vec<String>,
}

impl Alone {
    /// `unit`, its settings as `reading` answers them.
    fn of(unit: &Unit<'_>, reading: &Reading<'_>) -> Self {
        Self {
            image: unit.image.clone(),
            env: unit
                .env
                .iter()
                .filter_map(|(name, value)| match value {
                    Value::Constant(constant) => Some((name.clone(), constant.text())),
                    Value::Setting(setting) => {
                        set(unit.env, setting, reading.setting).map(|text| (name.clone(), text))
                    }
                    Value::Url(_) | Value::Secret(_) => None,
                })
                .collect(),
            keeps: unit
                .config_path
                .into_iter()
                .chain(unit.tmpfs.iter().map(String::as_str))
                .map(str::to_owned)
                .collect(),
            cap_add: KEPT
                .into_iter()
                .chain(granted(unit.shape))
                .map(str::to_owned)
                .collect(),
            devices: super::entry::passed(unit.shape).collect(),
            command: unit.command.clone(),
        }
    }
}

/// The service `service` of the stack's or of one of `installed`, its settings as `reading`
/// answers them; nothing where there is none.
pub(crate) fn alone(
    manifest: &Manifest,
    installed: &[Installed],
    service: &str,
    reading: &Reading<'_>,
) -> Option<Alone> {
    let secrets = plugin::Reading {
        setting: reading.setting,
        ..plugin::Reading::bare()
    };
    installed
        .iter()
        .flat_map(|one| one.services.iter().map(move |placed| (one, placed)))
        .find(|(_, placed)| placed.service == service)
        .map(|(one, placed)| Alone::of(&plugin::unit(one, placed, &secrets), reading))
        .or_else(|| {
            inputs::written(manifest, installed)
                .find(|one| one.id == service)
                .map(|one| Alone::of(&stack_unit(one, reading), reading))
        })
}

#[cfg(test)]
mod tests;
