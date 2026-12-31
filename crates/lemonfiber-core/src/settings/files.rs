use std::path::PathBuf;

use lemonfiber_manifest::container::Value;
use lemonfiber_manifest::{Manifest, Service};

use crate::app::Ctx;
use crate::config::env::quoted;
use crate::config::store::{self, Failure};
use crate::error::{Diagnose as _, Problem};
use crate::plugin::{Holding, Installed, Placed, Variable};
use crate::ports::filesystem::Readable;

use super::Resolved;

pub(crate) fn text(ctx: &Ctx, variables: &[Variable]) -> Result<String, Failure> {
    let secrets = super::Stores::read(ctx)?.secrets;
    Ok(variables
        .iter()
        .filter_map(|variable| {
            let value = match &variable.holding {
                Holding::Store(name) => secrets.value(name).map(str::to_owned),
                Holding::Crossing(setting) => crate::app::targets::recorded_secret(ctx, setting),
                Holding::Withheld => None,
            }?;
            let value = match &variable.within {
                Some(within) => lemonfiber_manifest::container::within::written(within, &value),
                None => value,
            };
            crate::config::env::is_one_line(&value)
                .then(|| format!("{}={}\n", variable.name, quoted::written(&value)))
        })
        .collect())
}

pub(crate) fn written(ctx: &Ctx, plugins: &[&Installed]) -> Result<(), Failure> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let beside: Vec<Installed> = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|one| plugins.iter().all(|plugin| plugin.plugin != one.plugin))
        .chain(plugins.iter().map(|plugin| (*plugin).clone()))
        .collect();
    written_by(ctx, plugins, &Resolved::of(ctx, manifest.as_ref(), &beside))
}

pub(crate) fn written_by(
    ctx: &Ctx,
    plugins: &[&Installed],
    resolved: &Resolved,
) -> Result<(), Failure> {
    let planned = resolved.reading(|reading| {
        plugins
            .iter()
            .flat_map(|plugin| {
                plugin.services.iter().filter_map(move |placed| {
                    crate::plugin::secrets_file(placed, reading)
                        .map(|path| (path, crate::plugin::variables(plugin, placed, reading)))
                })
            })
            .collect::<Vec<_>>()
    });
    for (path, variables) in planned {
        store::write(&path, &text(ctx, &variables)?)?;
    }
    Ok(())
}

/// Where a secrets file reads the value `key` names in the environment file from: the
/// secret store where the key is one filed there, and the credential itself otherwise.
pub(crate) fn holding_of(key: &str) -> Holding {
    match super::legacy::keyed(key) {
        Some(row) if row.secret => Holding::Store(row.name.to_owned()),
        _ => Holding::Crossing(key.to_owned()),
    }
}

/// Where a secrets file reads the value the secret store holds under `name` from: the store
/// for a secret with a name of its own, and the credential itself for one a service is
/// reached with.
pub(crate) fn held_under(name: &str) -> Holding {
    if super::is_named(name) {
        Holding::Store(name.to_owned())
    } else {
        holding_of(name)
    }
}

/// Every secrets file, the stack's own services' and each of `installed`'s, by the
/// service it is of, with every variable it holds.
pub(crate) fn every_file(
    manifest: Option<&Manifest>,
    installed: &[Installed],
    resolved: &Resolved,
) -> Vec<(String, PathBuf, Vec<Variable>)> {
    let mut files: Vec<(String, PathBuf, Vec<Variable>)> = manifest
        .into_iter()
        .flat_map(|manifest| crate::project::written(manifest, installed))
        .filter(|service| crate::project::names_a_secret(&service.env))
        .filter_map(|service| {
            resolved.secrets_file(&service.id).map(|path| {
                (
                    service.id.clone(),
                    path,
                    of_stack_service(service, resolved),
                )
            })
        })
        .collect();
    files.extend(resolved.reading(|reading| {
        installed
            .iter()
            .flat_map(|plugin| {
                plugin.services.iter().filter_map(move |placed| {
                    crate::plugin::secrets_file(placed, reading).map(|path| {
                        (
                            placed.service.clone(),
                            path,
                            crate::plugin::variables(plugin, placed, reading),
                        )
                    })
                })
            })
            .collect::<Vec<_>>()
    }));
    files
}

/// Rewrite every secrets file that reads `holding`, each value read from where it is held:
/// what a change to that value owes every entry that reads it. Answers each service whose
/// file was rewritten.
///
/// # Errors
///
/// Where a store cannot be read or a file cannot be written.
pub(crate) fn reread(
    ctx: &Ctx,
    manifest: Option<&Manifest>,
    installed: &[Installed],
    resolved: &Resolved,
    holding: &Holding,
) -> Result<Vec<String>, Failure> {
    let mut rewritten = Vec::new();
    for (service, path, variables) in every_file(manifest, installed, resolved) {
        if variables
            .iter()
            .any(|variable| variable.holding == *holding)
        {
            store::write(&path, &text(ctx, &variables)?)?;
            rewritten.push(service);
        }
    }
    Ok(rewritten)
}

/// Every adapter of `installed` whose `upstream.json` hands a secret the store holds as one
/// of `names`, its `upstream.json` written again with what the store holds now: what a
/// change to one of those values owes the adapter. Answers each service whose file was
/// written.
///
/// # Errors
///
/// Where there is no stack to write in, or a file cannot be written.
pub(crate) fn handed(
    ctx: &Ctx,
    installed: &[Installed],
    names: &[&str],
) -> Result<Vec<String>, Failure> {
    let handing: Vec<(&Installed, &Placed)> = installed
        .iter()
        .flat_map(|plugin| {
            plugin
                .services
                .iter()
                .filter(|placed| {
                    placed
                        .upstream
                        .values()
                        .any(|id| names.contains(&super::named(&plugin.plugin, id).as_str()))
                })
                .map(move |placed| (plugin, placed))
        })
        .collect();
    if handing.is_empty() {
        return Ok(Vec::new());
    }
    let stack = crate::app::project::directory(ctx).ok_or(Failure::Nowhere)?;
    handing
        .into_iter()
        .map(|(plugin, placed)| {
            crate::app::credentials::upstream_anew(ctx, plugin, &stack, placed)
                .map(|()| placed.service.clone())
                .map_err(|reason| Failure::NotWritten {
                    path: crate::plugin::configuration(&stack, &placed.service)
                        .join(lemonfiber_contract::adapter::UPSTREAM_FILE),
                    reason,
                })
        })
        .collect()
}

/// What is said where a value that changed could not be written into a file that reads it.
pub(crate) const UNREACHED: &str = "The value itself changed. A service reading it from this \
                                    file still holds the one it replaced until the file is \
                                    written again.";

/// [`reread`] over the stack and everything installed as they stand, once the value
/// `holding` names has changed, and [`handed`] where the secret store holds it.
///
/// # Errors
///
/// Where a store cannot be read or a file cannot be written, saying that the value changed
/// all the same.
pub(crate) fn reread_now(ctx: &Ctx, holding: &Holding) -> Result<(), Box<Problem>> {
    reread_without(ctx, holding, None).map(drop)
}

/// [`reread_now`], writing no file of the plugin `leaving`: one being taken off the machine
/// is owed no value, and its files are going with it. Answers each service whose secrets
/// file was written, which reads it only as it starts.
///
/// # Errors
///
/// As [`reread_now`].
pub(crate) fn reread_without(
    ctx: &Ctx,
    holding: &Holding,
    leaving: Option<&str>,
) -> Result<Vec<String>, Box<Problem>> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let installed: Vec<Installed> = crate::app::plugins::read(ctx)?
        .installed()
        .iter()
        .filter(|one| leaving != Some(one.plugin.as_str()))
        .cloned()
        .collect();
    let resolved = Resolved::of(ctx, manifest.as_ref(), &installed);
    let read = reread(ctx, manifest.as_ref(), &installed, &resolved, holding);
    let handed = match holding {
        Holding::Store(name) => handed(ctx, &installed, &[name.as_str()]),
        Holding::Crossing(_) | Holding::Withheld => Ok(Vec::new()),
    };
    read.and_then(|written| handed.map(|_| written))
        .map_err(|failure| {
            let mut problem = failure.problem();
            UNREACHED.clone_into(&mut problem.meaning);
            Box::new(problem)
        })
}

/// Each secrets file of `going` still there but those `returned` written again with what its
/// services may be handed now, and the `upstream.json` of each of its adapters still there
/// written with nothing where a secret it hands is no longer held: every one tried, and each
/// that could not be written, with why.
pub(crate) fn cleared(
    ctx: &Ctx,
    going: &Installed,
    returned: &std::collections::BTreeSet<PathBuf>,
) -> Vec<(PathBuf, String)> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let register = match crate::app::plugins::read(ctx) {
        Ok(register) => register,
        Err(why) => return vec![(PathBuf::from(&going.plugin), why.summary)],
    };
    let going = register.holds(&going.plugin).unwrap_or(going).clone();
    let installed: Vec<Installed> = register
        .installed()
        .iter()
        .filter(|one| one.plugin != going.plugin)
        .cloned()
        .chain(std::iter::once(going.clone()))
        .collect();
    let resolved = Resolved::of(ctx, manifest.as_ref(), &installed);
    let files = every_file(None, std::slice::from_ref(&going), &resolved)
        .into_iter()
        .filter(|(_, path, _)| !returned.contains(path))
        .filter(|(_, path, _)| path.exists())
        .filter_map(|(_, path, variables)| {
            text(ctx, &variables)
                .and_then(|text| store::write(&path, &text))
                .err()
                .map(|why| (path, why.to_string()))
        });
    let stack = crate::app::project::directory(ctx).unwrap_or_default();
    let unhanded = going
        .services
        .iter()
        .filter(|placed| !placed.upstream.is_empty())
        .map(|placed| {
            let at = crate::plugin::configuration(&stack, &placed.service)
                .join(lemonfiber_contract::adapter::UPSTREAM_FILE);
            (at, placed)
        })
        .filter(|(at, placed)| {
            at.exists()
                && crate::app::credentials::upstream_anew(ctx, &going, &stack, placed).is_err()
        })
        .filter_map(|(at, _)| {
            ctx.seams
                .confined
                .replaced(&at, &stack, b"{}", Readable::Private)
                .err()
                .map(|fault| (at, fault.message))
        });
    files.chain(unhanded).collect()
}

/// Every variable of a stack service's secrets file, each with where its value is read
/// from.
pub(crate) fn of_stack_service(service: &Service, resolved: &Resolved) -> Vec<Variable> {
    service
        .env
        .iter()
        .filter_map(|(name, value)| match value {
            Value::Secret(secret) => Some(Variable {
                name: name.clone(),
                holding: stack_holding(service, &secret.secret, resolved),
                within: secret.within.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// Where a stack service's secret is read from: the secret store, under the service's own
/// namespace, where it is its own and only the operator holds it, which is where the
/// plugin it moves into reads it too; a credential that crosses from another service,
/// where its holder keeps it, read there each time and never copied; and the credential
/// lemonfiber keeps for the service itself, under the stack's own name for it.
pub(crate) fn stack_holding(service: &Service, id: &str, resolved: &Resolved) -> Holding {
    let named = crate::settings::named(&service.id, id);
    if crate::settings::legacy::named(&named).is_some_and(|row| row.secret) {
        return Holding::Store(named);
    }
    match service.secret.iter().find(|secret| secret.id == id) {
        Some(secret) if secret.of != service.id => resolved.crossing_into(&service.id, &secret.of),
        Some(secret) if secret.recorded_with.is_some() => Holding::Store(named),
        _ => resolved.own_key(&service.id),
    }
}

pub(crate) fn forgotten(ctx: &Ctx, plugin: &Installed) {
    super::before::discarded(ctx, plugin);
    if let Some(files) = super::resolved::files_of(ctx) {
        for placed in &plugin.services {
            let _ = std::fs::remove_file(super::resolved::file_in(&files, &placed.service));
        }
    }
}
