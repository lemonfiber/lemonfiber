//! The services held back until the operator gives what they need to start: a setting
//! only the operator holds, a secret nobody has entered, or a setting holding a value
//! outside its choices.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::{choices, Value};
use lemonfiber_manifest::Manifest;

use crate::model::{Waiting, Wanted};
use crate::plugin::Installed;
use crate::topology::{Placed, Topology};

/// One secret a service reads, as the rules for waiting and setup's questions read it.
pub(crate) struct Read<'a> {
    /// Its name in the secret store.
    pub(crate) name: String,
    /// What holding it is for.
    pub(crate) why: &'a str,
    /// The service whose credential it is.
    pub(crate) of: &'a str,
    /// Whether only the operator holds it and the service needs it to start.
    pub(crate) needed_to_start: bool,
    /// Whether it is a code the service is claimed with, or hands on to claim the one it
    /// fronts with, which runs only once the operator has entered it.
    pub(crate) code: bool,
    /// The values of other settings under which it is asked for.
    pub(crate) needs: &'a choices::Needs,
}

/// One service's settings and secrets, as the rules for waiting and setup's questions
/// read them.
pub(crate) struct Reading<'a> {
    /// The service's id.
    pub(crate) service: &'a str,
    /// Its environment.
    pub(crate) env: &'a BTreeMap<String, Value>,
    /// Every secret it reads.
    pub(crate) secrets: Vec<Read<'a>>,
}

/// Every service `manifest` and `installed` hold, each once, with its settings and secrets:
/// the stack's own the project writes an entry for, then each installed plugin's.
pub(crate) fn readings<'a>(manifest: &'a Manifest, installed: &'a [Installed]) -> Vec<Reading<'a>> {
    let stack = crate::project::written(manifest, installed).map(|service| {
        let container = service.container();
        let secrets = service
            .secret
            .iter()
            .map(|secret| Read {
                name: super::named(container.namespace, &secret.id),
                why: &secret.why,
                of: &secret.of,
                needed_to_start: secret.needed_to_start(),
                code: false,
                needs: &secret.needs,
            })
            .collect::<Vec<_>>();
        Reading {
            service: container.id,
            env: container.env,
            secrets,
        }
    });
    let plugins = installed.iter().flat_map(|one| {
        one.services.iter().map(move |placed| {
            let codes = one.codes(placed);
            let secrets = one
                .declared
                .secrets
                .iter()
                .filter(|secret| {
                    reads(&placed.fields.env, &secret.id)
                        || placed.upstream.values().any(|handed| *handed == secret.id)
                        || codes.contains(&secret.id)
                })
                .map(|secret| Read {
                    name: super::named(&one.plugin, &secret.id),
                    why: &secret.why,
                    of: &secret.of,
                    needed_to_start: secret.needed_to_start,
                    code: codes.contains(&secret.id),
                    needs: &secret.needs,
                })
                .collect::<Vec<_>>();
            Reading {
                service: placed.service.as_str(),
                env: &placed.fields.env,
                secrets,
            }
        })
    });
    stack.chain(plugins).collect()
}

/// Every service `manifest` and `installed` hold that waits for something, each with
/// what it waits for, where `recorded` says what each setting holds and `held` whether a
/// secret, by its name in the secret store, holds a value, or, where it is a code a part is
/// claimed with, whether nothing waits for it.
pub(crate) fn waiting(
    manifest: &Manifest,
    installed: &[Installed],
    recorded: &dyn Fn(&str) -> Option<String>,
    held: &dyn Fn(&str) -> bool,
) -> Vec<Waiting> {
    let readings = readings(manifest, installed);
    let described = super::readers::described(readings.iter().map(|reading| reading.env));
    readings
        .into_iter()
        .filter_map(|reading| {
            let wants = wanted(reading.env, &reading.secrets, &described, recorded, held);
            (!wants.is_empty()).then(|| Waiting {
                service: reading.service.to_owned(),
                wants,
            })
        })
        .collect()
}

/// Whether `env` reads the secret `id`.
fn reads(env: &BTreeMap<String, Value>, id: &str) -> bool {
    env.values()
        .any(|value| matches!(value, Value::Secret(read) if read.secret == id))
}

/// What a service whose environment is `env` and whose secrets are `secrets` waits for,
/// each setting with what `described` says it is for.
fn wanted(
    env: &BTreeMap<String, Value>,
    secrets: &[Read<'_>],
    described: &BTreeMap<String, String>,
    recorded: &dyn Fn(&str) -> Option<String>,
    held: &dyn Fn(&str) -> bool,
) -> Vec<Wanted> {
    let holds = |name: &str| recorded(name).or_else(|| choices::defaulted(env, name));
    let mut wants: Vec<Wanted> = Vec::new();
    for value in env.values() {
        let Value::Setting(read) = value else {
            continue;
        };
        let offered = choices::offered(env, &read.setting, &holds);
        let held_back = match recorded(&read.setting) {
            None => read.recorded_with.is_some() && choices::met(&read.needs, &holds),
            Some(value) => offered.as_ref().is_some_and(|one| !one.contains(&value)),
        };
        let want = Wanted::Setting {
            setting: read.setting.clone(),
            choices: offered,
            description: super::readers::description(&read.setting, described),
        };
        if held_back && !wants.contains(&want) {
            wants.push(want);
        }
    }
    wants.extend(
        secrets
            .iter()
            .filter(|secret| {
                (secret.needed_to_start || secret.code)
                    && choices::met(secret.needs, &holds)
                    && !held(&secret.name)
            })
            .map(|secret| Wanted::Secret {
                secret: secret.name.clone(),
                shown: secret.code.then(|| {
                    format!(
                        "{}. Where the part turns out to be claimed already, any code entered \
                         starts it. Where that claim is somebody else's, it is stopped again: \
                         empty config/{} in the stack directory, which deletes its settings \
                         and all else it keeps there, then enter a new code",
                        secret.why, secret.of
                    )
                }),
            }),
    );
    wants
}

/// Every service held back, each with what it waits for, and every service held back with
/// one of them, waiting for that one, as [`through`] holds it.
pub(crate) fn held_back(
    manifest: &Manifest,
    installed: &[Installed],
    recorded: &dyn Fn(&str) -> Option<String>,
    held: &dyn Fn(&str) -> bool,
    topology: &Topology,
) -> Vec<Waiting> {
    through(
        waiting(manifest, installed, recorded, held),
        topology,
        installed,
    )
}

/// `waiting`, with every service held back with one of them held back too, waiting for
/// that one: each `topology` places inside one, each of `installed` declared `with` one,
/// and each joined sibling of `installed` where every service naming it in `joins` is.
pub(crate) fn through(
    mut waiting: Vec<Waiting>,
    topology: &Topology,
    installed: &[Installed],
) -> Vec<Waiting> {
    loop {
        let mut more: Vec<Waiting> = Vec::new();
        for (service, wanted) in held_with(&waiting, topology, installed) {
            let known = |one: &Waiting| one.service == service;
            if !waiting.iter().any(known) && !more.iter().any(known) {
                more.push(Waiting {
                    service: service.to_owned(),
                    wants: vec![wanted],
                });
            }
        }
        if more.is_empty() {
            return waiting;
        }
        waiting.extend(more);
    }
}

/// Each service held back with one of `waiting`, and the one it waits for: each `topology`
/// places inside one, each of `installed` declared `with` one, and each joined sibling of
/// `installed` every service naming it in `joins` is, beside the first of those.
fn held_with<'a>(
    waiting: &[Waiting],
    topology: &'a Topology,
    installed: &'a [Installed],
) -> Vec<(&'a str, Wanted)> {
    let held = |id: &str| waiting.iter().any(|one| one.service == id);
    let inside = topology
        .placed
        .iter()
        .filter_map(|(service, placed)| match placed {
            Placed::Inside(host) if held(host.as_str()) => Some((
                service.as_str(),
                Wanted::Service {
                    service: host.clone(),
                },
            )),
            _ => None,
        });
    let beside = installed
        .iter()
        .flat_map(|one| &one.services)
        .filter_map(|placed| {
            let with = placed
                .fields
                .with
                .as_ref()
                .filter(|with| held(with.as_str()))?;
            Some((
                placed.service.as_str(),
                Wanted::Beside {
                    service: with.clone(),
                },
            ))
        });
    let joined = installed.iter().flat_map(move |one| {
        one.services.iter().filter_map(move |sibling| {
            let mut naming = one
                .services
                .iter()
                .filter(|placed| placed.fields.joins.contains(&sibling.service));
            let first = naming.next()?;
            (held(first.service.as_str()) && naming.all(|placed| held(placed.service.as_str())))
                .then(|| {
                    (
                        sibling.service.as_str(),
                        Wanted::Beside {
                            service: first.service.clone(),
                        },
                    )
                })
        })
    });
    inside.chain(beside).chain(joined).collect()
}
