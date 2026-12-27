use std::collections::BTreeMap;

use lemonfiber_manifest::container::choices::{self, Choice};
use lemonfiber_manifest::container::egressed::Egress;
use lemonfiber_manifest::container::{Constant, Network, Value, NAMESPACED};
use lemonfiber_manifest::schedule::Schedule;
use lemonfiber_manifest::Manifest;

use crate::config::reads_as_off;
use crate::egress::CLOSED;
use crate::model::{Choosable, Owner, Reader};
use crate::plugin::Installed;

use super::inside::Held;
use super::opening::{self, Opening};

/// What a reader names in place of a variable where the setting says when its service runs.
pub(crate) const SCHEDULE: &str = "schedule";

#[derive(Debug, Default)]
pub(crate) struct Readers {
    pub(crate) settings: BTreeMap<String, Vec<Reader>>,
    pub(crate) secrets: BTreeMap<String, Vec<Reader>>,
    pub(crate) choices: BTreeMap<String, Vec<Choosable>>,
    pub(crate) descriptions: BTreeMap<String, String>,
    pub(crate) openings: BTreeMap<String, Vec<Opening>>,
    pub(crate) inside: BTreeMap<String, Held>,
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

    fn open(&mut self, service: &str, egress: Option<&Egress>) {
        for (setting, opening) in opening::openings(service, egress) {
            self.openings.entry(setting).or_default().push(opening);
        }
    }

    /// The setting that decides whether `service`, declaring `network`, is held inside the
    /// stack, said to be read by it, with what the manifest says of it and of its two values.
    fn hold(&mut self, service: &str, network: Option<&Network>) {
        let Some(held) = Held::of(service, network) else {
            return;
        };
        let setting = held.setting().to_owned();
        self.settings
            .entry(setting.clone())
            .or_default()
            .push(held.reader());
        self.choices.insert(setting.clone(), held.choices());
        self.descriptions
            .insert(setting.clone(), held.description().to_owned());
        self.inside.insert(setting, held);
    }

    /// Each setting that opens something said to be read by the services it opens it to,
    /// closed while the operator set none, with what it is for where no reference says and
    /// its two values where no variable reads it. A service whose variable already reads it
    /// at a default that is off is not named again.
    fn opened(&mut self) {
        for (setting, openings) in &self.openings {
            let reading = self.settings.entry(setting.clone()).or_default();
            if reading.is_empty() {
                self.choices
                    .insert(setting.clone(), opening::choices(openings));
            }
            for opening in openings {
                let said = reading.iter().any(|one| {
                    one.service == opening.service
                        && one.met
                        && one.default.as_deref().is_some_and(reads_as_off)
                });
                if !said {
                    reading.push(Reader {
                        service: opening.service.clone(),
                        variable: opening::READ_AS.to_owned(),
                        default: Some(CLOSED.to_owned()),
                        needs: BTreeMap::new(),
                        met: true,
                    });
                }
            }
            self.descriptions
                .entry(setting.clone())
                .or_insert_with(|| opening::description(openings));
        }
    }

    /// Whether `setting` is read only to open something, so it is on or off and nothing
    /// else.
    pub(crate) fn only_opens(&self, setting: &str) -> bool {
        self.openings.contains_key(setting)
            && self
                .settings
                .get(setting)
                .is_some_and(|reading| reading.iter().all(|one| one.variable == opening::READ_AS))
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
        readers.open(container.id, container.egress);
        readers.hold(container.id, container.network);
    }
    for one in installed {
        for placed in &one.services {
            readers.add(&placed.service, &one.plugin, &placed.fields.env, recorded);
            if let Some(schedule) = &placed.fields.schedule {
                readers.timed(&placed.service, schedule);
            }
            readers.open(&placed.service, placed.fields.egress.as_ref());
            readers.hold(&placed.service, placed.fields.network.as_ref());
        }
    }
    readers.opened();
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
