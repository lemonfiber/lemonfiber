use std::collections::BTreeMap;

use lemonfiber_manifest::container::choices::{self, Choice};
use lemonfiber_manifest::container::{Constant, Value, NAMESPACED};
use lemonfiber_manifest::schedule::Schedule;
use lemonfiber_manifest::Manifest;

use crate::model::{Choosable, Owner, Reader};
use crate::plugin::Installed;

/// What a reader names in place of a variable where the setting says when its service runs.
pub(crate) const SCHEDULE: &str = "schedule";

#[derive(Debug, Default)]
pub(crate) struct Readers {
    pub(crate) settings: BTreeMap<String, Vec<Reader>>,
    pub(crate) secrets: BTreeMap<String, Vec<Reader>>,
    pub(crate) choices: BTreeMap<String, Vec<Choosable>>,
    pub(crate) descriptions: BTreeMap<String, String>,
}

impl Readers {
    fn timed(&mut self, service: &str, schedule: &Schedule) {
        self.settings
            .entry(schedule.setting.clone())
            .or_default()
            .push(Reader {
                service: service.to_owned(),
                variable: SCHEDULE.to_owned(),
                default: Some(schedule.default.clone()),
                needs: BTreeMap::new(),
                met: true,
            });
    }

    fn add(
        &mut self,
        service: &str,
        namespace: &str,
        env: &BTreeMap<String, Value>,
        recorded: &dyn Fn(&str) -> Option<String>,
    ) {
        let held = |name: &str| recorded(name).or_else(|| choices::defaulted(env, name));
        for (setting, description) in described([env]) {
            self.descriptions.entry(setting).or_insert(description);
        }
        for (variable, value) in env {
            let (into, name, default, needs) = match value {
                Value::Setting(setting) => {
                    if let Some(one_of) = &setting.one_of {
                        self.choices
                            .entry(setting.setting.clone())
                            .or_insert_with(|| choosable(one_of, &held));
                    }
                    (
                        &mut self.settings,
                        setting.setting.clone(),
                        Some(setting.default.text()),
                        Some(&setting.needs),
                    )
                }
                Value::Secret(secret) => (
                    &mut self.secrets,
                    super::named(namespace, &secret.secret),
                    None,
                    None,
                ),
                Value::Constant(_) | Value::Url(_) => continue,
            };
            into.entry(name).or_default().push(Reader {
                service: service.to_owned(),
                variable: variable.clone(),
                default,
                needs: needs.map(texts).unwrap_or_default(),
                met: needs.is_none_or(|needs| choices::met(needs, &held)),
            });
        }
    }
}

/// Every value `one_of` lists, each with what it needs and whether `held` meets it.
pub(crate) fn choosable(
    one_of: &[Choice],
    held: &dyn Fn(&str) -> Option<String>,
) -> Vec<Choosable> {
    one_of
        .iter()
        .flat_map(|choice| {
            choice.values().iter().map(move |value| Choosable {
                value: value.text(),
                needs: choice.needs().map(texts).unwrap_or_default(),
                open: choice.needs().is_none_or(|needs| choices::met(needs, held)),
                description: choice.description().map(str::to_owned),
            })
        })
        .collect()
}

/// What the setting `name` is for: the core's word for one of its own, else the first
/// description `described` holds of it.
pub(crate) fn description(name: &str, described: &BTreeMap<String, String>) -> Option<String> {
    super::own::described(name).or_else(|| described.get(name).cloned())
}

/// The first description each setting a reference in `envs` describes is given.
pub(crate) fn described<'a>(
    envs: impl IntoIterator<Item = &'a BTreeMap<String, Value>>,
) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for value in envs.into_iter().flat_map(BTreeMap::values) {
        if let Value::Setting(setting) = value {
            if let Some(description) = &setting.description {
                found
                    .entry(setting.setting.clone())
                    .or_insert_with(|| description.clone());
            }
        }
    }
    found
}

/// `needs`, each value as the text a variable holds.
pub(crate) fn texts(needs: &choices::Needs) -> BTreeMap<String, Vec<String>> {
    needs
        .iter()
        .map(|(setting, values)| (setting.clone(), values.iter().map(Constant::text).collect()))
        .collect()
}

/// Every setting and secret `manifest`'s services and `installed`'s read, with what each
/// reference needs and every value a setting accepts, as `recorded` says what each
/// setting holds.
pub(crate) fn readers(
    manifest: &Manifest,
    installed: &[Installed],
    recorded: &dyn Fn(&str) -> Option<String>,
) -> Readers {
    let mut readers = Readers::default();
    for service in &manifest.services {
        let container = service.container();
        readers.add(container.id, container.namespace, container.env, recorded);
        if let Some(schedule) = &service.schedule {
            readers.timed(&service.id, schedule);
        }
    }
    for one in installed {
        for placed in &one.services {
            readers.add(&placed.service, &one.plugin, &placed.fields.env, recorded);
            if let Some(schedule) = &placed.fields.schedule {
                readers.timed(&placed.service, schedule);
            }
        }
    }
    for switch in crate::outbound::behalf::switches(&manifest.services, installed) {
        readers.settings.entry(switch.clone()).or_default();
        readers.choices.entry(switch).or_insert_with(|| {
            crate::outbound::behalf::CHOSEN
                .iter()
                .map(|(value, description)| Choosable {
                    value: (*value).to_owned(),
                    needs: BTreeMap::new(),
                    open: true,
                    description: Some((*description).to_owned()),
                })
                .collect()
        });
    }
    for read in readers
        .settings
        .values_mut()
        .chain(readers.secrets.values_mut())
    {
        read.sort();
    }
    readers
}

pub(crate) fn whose(name: &str) -> Owner {
    if let Some((plugin, _)) = crate::outbound::behalf::switched(name) {
        return Owner::Namespace {
            namespace: plugin.to_owned(),
        };
    }
    name.split_once(NAMESPACED)
        .map_or(Owner::Core, |(namespace, _)| Owner::Namespace {
            namespace: namespace.to_owned(),
        })
}

pub(crate) fn services(readers: &[Reader]) -> Vec<String> {
    let mut services: Vec<String> = readers.iter().map(|one| one.service.clone()).collect();
    services.sort();
    services.dedup();
    services
}
