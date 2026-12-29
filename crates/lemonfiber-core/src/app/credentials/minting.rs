//! Replacing a secret lemonfiber minted for a plugin's upstream.
//!
//! The upstream reads its credential from its own settings, which it rewrites once it runs,
//! so the new value is written where the old one stands rather than from the template: the
//! line the kept template puts the placeholder on is found by the text around it, and only
//! the value there changes. Every file is worked out before anything is held or written, so
//! a file whose line is gone refuses the replacement with the old value still in force.
//!
//! **A service is stopped while its file is written.** It reads the file only as it starts,
//! and one that writes its settings as it stops would put the old value back over the new.
//! So each running service whose file is rewritten stops first, its file is read again, and
//! it starts on what was written. An adapter reads its `upstream.json` on each use, and is
//! left running.
//!
//! **Every copy is reached in the same run.** A secrets file anywhere on the machine that
//! reads the secret, the plugin's own or another service's it crosses to, is written again
//! and its service restarted. Where the upstream is a curator, the indexer's application,
//! the subtitle finder, a quality sync and the request gate's route each hold the key
//! too, and each is given the new one: a copy left behind is one that stops working the
//! moment the replacement lands.

use std::path::{Path, PathBuf};

use super::rotating::would_rotate;
use crate::app::Ctx;
use crate::credential::{fingerprint, Held, Propagation, Reach, Rotation, Settled};
use crate::journal::{Change, Kind};
use crate::plugin::program::Starting;
use crate::plugin::{Installed, Placed, Secret};
use crate::ports::filesystem::{Beneath, Readable};
use crate::seed::State;
use crate::wiring::{Filler, Fillers};

mod reading;
use reading::{over, read_anew};

/// Where a rehearsal says a minted secret's new value is written beside the starting files
/// that name it.
const BESIDE: &str = "the service's secrets file and its adapter's upstream.json";

/// What the egress guard's hold on its control credential is reported as.
const GUARD_CONTROL: &str = "the egress guard's control server";

/// The installed `plugin` that `held` is a secret lemonfiber minted for, and the secret.
pub(super) fn minted<'a>(
    held: &Held,
    plugin: &str,
    installed: &'a [Installed],
) -> Option<(&'a Installed, &'a Secret)> {
    installed
        .iter()
        .filter(|owner| owner.plugin == plugin)
        .find_map(|owner| {
            owner
                .declared
                .secrets
                .iter()
                .find(|secret| {
                    secret.minted && held.setting == crate::settings::named(plugin, &secret.id)
                })
                .map(|secret| (owner, secret))
        })
}

/// What a minted secret is replaced amid: who fills what, which says which other services
/// hold a copy of it.
pub(crate) struct Amid<'a> {
    /// Who fills each ask, and where each is reached.
    pub(crate) fillers: &'a Fillers,
}

/// What replacing a secret does where a service it has to start again mounts a data location
/// that is not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Away {
    /// Nothing is replaced, and the old value stays in force.
    Refuses,
    /// It is replaced, since an access ends with it, and the service is left stopped.
    LeavesStopped,
}

/// Replace the minted secret `secret` of `installed` with a fresh value, everywhere it is
/// written and in every copy another service holds, and restart what reads it.
pub(super) async fn rotate(
    ctx: &Ctx,
    held: &Held,
    installed: &Installed,
    secret: &Secret,
    amid: &Amid<'_>,
) -> Rotation {
    if ctx.dry_run {
        return would_rotate(held, &replacing(ctx, installed, &secret.id).await);
    }
    replaced(ctx, &held.name, installed, secret, (amid, Away::Refuses)).await
}

/// What a rehearsal says about replacing `installed`'s minted `secret`: each service it
/// would stop for the while, and each starting file that names the secret, by where it is
/// and each placeholder there, read off the files kept as the plugin shipped them.
async fn replacing(ctx: &Ctx, installed: &Installed, secret: &str) -> String {
    let naming: Vec<(String, String)> = crate::app::project::directory(ctx)
        .zip(crate::app::plugins::kept::root(ctx, &installed.plugin))
        .and_then(|(stack, kept)| {
            crate::plugin::seeding::shipped_by(installed, &kept)
                .ok()
                .map(|shipped| (stack, shipped))
        })
        .map(|(stack, shipped)| {
            shipped
                .iter()
                .filter_map(|file| {
                    let placeholders: Vec<String> = crate::plugin::placeholding(&file.bytes)
                        .iter()
                        .filter(|one| one.secret == secret)
                        .map(crate::plugin::Placeholding::named)
                        .collect();
                    let at = crate::plugin::configuration(&stack, &file.service).join(&file.path);
                    (!placeholders.is_empty()).then(|| {
                        (
                            file.service.clone(),
                            format!("{} at {}", at.display(), placeholders.join(" and ")),
                        )
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let (owners, mut written): (Vec<String>, Vec<String>) = naming.into_iter().unzip();
    written.push(BESIDE.to_owned());
    let stopping = match crate::app::project::running_with_insiders(ctx, &owners).await {
        Ok(stopping) => stopping,
        Err(why) => {
            return format!("a real run would replace nothing, since {why}. Nothing was replaced.")
        }
    };
    if let Err(why) = over(ctx, installed, secret, &stopping).await {
        return format!("a real run would replace nothing, since {why}. Nothing was replaced.");
    }
    let stopped = if stopping.is_empty() {
        String::new()
    } else {
        format!("stop {} for the while, ", stopping.join(", "))
    };
    format!(
        "a real run would mint a new value, {stopped}write it where the old one stands in {}, \
         and restart what reads it. Nothing was replaced.",
        written.join(", ")
    )
}

/// Replace the secret lemonfiber minted as `filler`'s credential, on a run that means it:
/// what taking a key back from a service that held a copy of it is, as well as what a
/// rotation asked for is. Nothing where its plugin mints none or is not installed.
pub(crate) async fn reminted(ctx: &Ctx, filler: &Filler, amid: &Amid<'_>) -> Option<Rotation> {
    let (plugin, setting) = (filler.brought_by()?, filler.minted.as_deref()?);
    let register = crate::app::plugins::read(ctx).ok()?;
    let (installed, secret) = register
        .installed()
        .iter()
        .filter(|owner| owner.plugin == plugin)
        .find_map(|owner| {
            owner
                .declared
                .secrets
                .iter()
                .find(|one| one.minted && crate::settings::named(plugin, &one.id) == setting)
                .map(|one| (owner, one))
        })?;
    let name = format!("{plugin} {}", secret.id);
    Some(replaced(ctx, &name, installed, secret, (amid, Away::LeavesStopped)).await)
}

/// The replacement itself, reported as `name`.
async fn replaced(
    ctx: &Ctx,
    name: &str,
    installed: &Installed,
    declared: &Secret,
    (amid, away): (&Amid<'_>, Away),
) -> Rotation {
    let secret = declared.id.as_str();
    let refused = |detail: String| Rotation::stopped(name, Settled::Refused { detail });
    let Some((stack, kept)) = crate::app::project::directory(ctx)
        .zip(crate::app::plugins::kept::root(ctx, &installed.plugin))
    else {
        return refused("there is no stack directory to find the service's settings in".to_owned());
    };
    let Some(value) =
        crate::plugin::seeding::shapes(&kept).minted(ctx.seams.random.as_ref(), secret)
    else {
        return refused(crate::plugin::seeding::UNMINTED.to_owned());
    };
    let kept_at = (stack.as_path(), kept.as_path());
    let (files, stopped) = match readied(ctx, installed, kept_at, (secret, &value), away).await {
        Ok(readied) => readied,
        Err(detail) => return refused(detail),
    };
    let mut consumers: Vec<Propagation> = files
        .iter()
        .map(|(service, path, bytes)| {
            let written = ctx
                .seams
                .confined
                .written(path, &stack, bytes, Readable::Owner)
                .err()
                .map(|fault| fault.message);
            reached(service, written)
        })
        .collect();
    let setting = crate::settings::named(&installed.plugin, secret);
    let (readers, unwritten) = read_anew(ctx, installed, &setting);
    let running = crate::settings::running(ctx, &readers).await;
    let unseen: Vec<Propagation> = running
        .as_ref()
        .err()
        .filter(|_| unwritten.is_none())
        .into_iter()
        .flat_map(|why| {
            readers
                .iter()
                .filter(|service| !stopped.contains(service))
                .map(|service| Propagation::failed(service, &crate::settings::unseen(service, why)))
        })
        .collect();
    consumers.extend(
        readers
            .iter()
            .filter(|service| unseen.iter().all(|one| one.consumer != **service))
            .map(|service| reached(service, unwritten.clone())),
    );
    consumers.extend(handed(ctx, installed, &stack, secret));
    let unreached: Vec<String> = consumers
        .iter()
        .filter(|one| matches!(one.reach, Reach::Failed { .. }))
        .map(|one| one.consumer.clone())
        .collect();
    consumers.extend(unseen);
    let mut services = running.unwrap_or_default();
    services.retain(|service| !stopped.contains(service));
    services.extend(stopped.iter().cloned());
    let down = match away {
        Away::Refuses => Vec::new(),
        Away::LeavesStopped => {
            let (starting, down) = crate::settings::left_stopped(ctx, &services, &stopped).await;
            services = starting;
            down
        }
    };
    let stopped: Vec<String> = stopped
        .into_iter()
        .filter(|service| services.contains(service))
        .collect();
    consumers.extend(
        down.iter()
            .map(|(service, why)| Propagation::pending(service, why)),
    );
    for (service, why) in crate::settings::resumed(ctx, &services, &stopped).await {
        consumers.push(Propagation::failed(
            &service,
            &crate::settings::unrisen(&service, &why),
        ));
    }
    consumers.extend(secured(ctx, installed, amid).await);
    consumers.extend(copies(ctx, &declared.of, amid).await);
    if unreached.is_empty() {
        return Rotation::landed(name, &fingerprint(&value), consumers);
    }
    let detail = format!(
        "the new value is held, but what {} reads it from could not be written; \
         {} writes a fresh one everywhere it is read",
        unreached.join(", "),
        crate::plugin::rotate_command(&setting)
    );
    Rotation::unreached(name, &detail, consumers)
}

/// What a starting file holds once it is replaced: the service it is of, where it is and
/// its bytes.
type Rewritten = (String, PathBuf, Vec<u8>);

/// `value` held as `installed`'s `secret`, with each starting file that names it worked out
/// for `value` and not yet written, and every running service that reads one stopped, those
/// inside its network with it: the files, and what was stopped and is to be started again.
///
/// The files are read once before anything stops, so one whose line is gone interrupts
/// nothing, and again once their services have, which may write them as they stop.
///
/// # Errors
///
/// Why not, with the old value in force and everything stopped started again.
async fn readied(
    ctx: &Ctx,
    installed: &Installed,
    (stack, kept): (&Path, &Path),
    (secret, value): (&str, &str),
    away: Away,
) -> Result<(Vec<Rewritten>, Vec<String>), String> {
    let found = rewritten(ctx, installed, stack, kept, secret, value)?;
    let owners: Vec<String> = found.iter().map(|(service, ..)| service.clone()).collect();
    let stopped = crate::app::project::running_with_insiders(ctx, &owners).await?;
    if away == Away::Refuses {
        over(ctx, installed, secret, &stopped).await?;
    }
    if stopped.is_empty() {
        held_anew(ctx, installed, (secret, value), &found)?;
        return Ok((found, stopped));
    }
    ctx.narrator
        .say(&format!(
            "replacing {} {secret} stops {} while it is written",
            installed.plugin,
            stopped.join(", ")
        ))
        .await;
    let held = crate::settings::paused(ctx, &stopped)
        .await
        .and_then(|()| rewritten(ctx, installed, stack, kept, secret, value))
        .and_then(|files| {
            held_anew(ctx, installed, (secret, value), &files)?;
            Ok(files)
        });
    match held {
        Ok(files) => Ok((files, stopped)),
        Err(why) => {
            let down = crate::settings::resumed(ctx, &stopped, &stopped).await;
            Err(std::iter::once(why)
                .chain(down.iter().map(|(service, why)| {
                    format!("{service}: {}", crate::settings::unrisen(service, why))
                }))
                .collect::<Vec<_>>()
                .join("; "))
        }
    }
}

/// Every other service holding a copy of the key of the service `of`, each given the new
/// one.
///
/// Only the copies this stack has: no indexer, no subtitle finder or no quality sync is a
/// consumer that is not there rather than one left behind. The request gate holds a key of
/// its own on the curator's adapter, and no copy of this one.
async fn copies(ctx: &Ctx, of: &str, amid: &Amid<'_>) -> Vec<Propagation> {
    let named = amid
        .fillers
        .service(of)
        .map_or(of, |filler| filler.name.as_str());
    let held = [
        (
            crate::seed::run::resync_application(ctx, amid.fillers, of).await,
            format!("supplies {named} with indexers"),
        ),
        (
            crate::seed::run::rewatch(ctx, amid.fillers, of).await,
            format!("finds subtitles for {named}"),
        ),
        (
            crate::seed::run::reprofile(ctx, amid.fillers, of).await,
            format!("holds {named}'s quality profiles"),
        ),
    ];
    let mut copies = Vec::new();
    for (holders, what) in held {
        for (holder, state) in holders {
            copies.push(copy(format!("{holder}, which {what}"), state));
        }
    }
    copies
}

/// What a copy says that ended neither holding the new key nor failing in words of its
/// own.
const UNTAKEN: &str = "it did not take the new key; lemonfiber seed says why";

/// One copy, and whether it now holds the new key.
fn copy(consumer: String, state: State) -> Propagation {
    let reach = match state {
        State::Failed { detail } => Reach::Failed {
            detail: crate::config::store::withheld_text(&detail),
        },
        settled if settled.is_settled() => Reach::Updated,
        _ => Reach::Failed {
            detail: UNTAKEN.to_owned(),
        },
    };
    Propagation { consumer, reach }
}

/// Each seeded starting file of `installed` kept at `kept` that names `secret`, with the
/// new value where the old one stands in `stack`, by its service and where it is; or why
/// one cannot be.
fn rewritten(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    kept: &Path,
    secret: &str,
    value: &str,
) -> Result<Vec<Rewritten>, String> {
    let mut files = Vec::new();
    for placed in &installed.services {
        let templates = crate::plugin::program::shipped(Some(Starting {
            root: kept,
            service: &placed.service,
        }))?;
        for (path, template) in templates {
            let at = crate::plugin::configuration(stack, &placed.service).join(&path);
            let current = match ctx.seams.confined.read(&at, stack) {
                Beneath::Read(text) => text,
                Beneath::Absent => return Err(format!("{} is not there", at.display())),
                Beneath::Escaped => {
                    return Err(format!("{} is reached through a link", at.display()))
                }
            };
            let replaced = crate::plugin::seeding::replaced(
                &template,
                current.as_bytes(),
                secret,
                value,
                ctx.seams.random.as_ref(),
            )
            .map_err(|why| format!("{}: {why}", at.display()))?;
            if let Some(bytes) = replaced {
                files.push((placed.service.clone(), at, bytes));
            }
        }
    }
    Ok(files)
}

/// Hold `value` as `installed`'s `secret`, journalled by the fingerprints of the value it
/// replaces and of itself, with each of `files` about to be written with it, by its
/// checksum alone, so the record of every file stands before the file is written.
fn held_anew(
    ctx: &Ctx,
    installed: &Installed,
    (secret, value): (&str, &str),
    files: &[Rewritten],
) -> Result<(), String> {
    let at = crate::settings::secrets_at(ctx)
        .zip(crate::app::targets::layout(ctx))
        .ok_or_else(|| crate::config::store::Failure::Nowhere.to_string())?;
    let (secrets, paths) = at;
    let name = crate::settings::named(&installed.plugin, secret);
    let stamp = ctx.stamp();
    let operation = crate::plugin::owner(&installed.plugin);
    let keeping = [crate::settings::Keeping {
        name: &name,
        value,
        from: crate::settings::Source::Minted,
        at: ctx.seconds(),
    }];
    crate::settings::kept(&secrets, &keeping, ctx.seams.random.as_ref(), &|replaced| {
        let seeded = files.iter().map(|(_, path, bytes)| Change {
            at: stamp,
            operation: operation.clone(),
            target: path.display().to_string(),
            kind: Kind::Seeded {
                path: path.display().to_string(),
                plugin: installed.plugin.clone(),
                secret: secret.to_owned(),
                written: crate::materialised::checksum(bytes),
            },
        });
        let changes: Vec<Change> = replaced
            .iter()
            .map(|one| Change {
                at: stamp,
                operation: operation.clone(),
                target: one.name.clone(),
                kind: Kind::Secret {
                    name: one.name.clone(),
                    from: crate::settings::Source::Minted.as_str().to_owned(),
                    previous: one.previous.clone(),
                    current: one.current.clone(),
                    filed: None,
                },
            })
            .chain(seeded)
            .collect();
        crate::app::recover::journalled(&paths.journal(), &changes)
    })
    .map_err(|failure| failure.to_string())
}

/// Each adapter of `installed` that hands its upstream `secret`, its `upstream.json`
/// written again with what the store holds now.
fn handed(ctx: &Ctx, installed: &Installed, stack: &Path, secret: &str) -> Vec<Propagation> {
    installed
        .services
        .iter()
        .filter(|placed| hands_it(placed, secret))
        .map(|placed| {
            reached(
                &placed.service,
                upstream_anew(ctx, installed, stack, placed).err(),
            )
        })
        .collect()
}

/// `placed`'s `upstream.json` beneath `stack` written again with what the store holds
/// for `installed` now, a code that lapses it holds none of left out.
///
/// # Errors
///
/// Why it could not be written, never naming a value.
pub(crate) fn upstream_anew(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    placed: &Placed,
) -> Result<(), String> {
    let secrets = crate::settings::Stores::of(ctx).secrets;
    let held = |id: &str| {
        secrets
            .value(&crate::settings::named(&installed.plugin, id))
            .map(str::to_owned)
    };
    let at = crate::plugin::configuration(stack, &placed.service)
        .join(lemonfiber_contract::adapter::UPSTREAM_FILE);
    crate::plugin::seeding::upstream(&placed.upstream, &installed.declared.awaited(), &held)
        .and_then(|text| {
            ctx.seams
                .confined
                .written(&at, stack, text.as_bytes(), Readable::Owner)
                .map_err(|fault| fault.message)
        })
}

/// The egress guard among `installed`'s services, asked to hold its control server to
/// the credential it now holds, where it did more than hold it at once.
async fn secured(ctx: &Ctx, installed: &Installed, amid: &Amid<'_>) -> Option<Propagation> {
    let now = ctx.seams.clock.now();
    let secured = crate::seed::run::secured_by(ctx, amid.fillers, &installed.plugin, now).await?;
    match &secured {
        crate::seed::run::Secured::Restarted { service } => Some(Propagation::updated(&format!(
            "{service}, restarted to take it up"
        ))),
        crate::seed::run::Secured::Untaken { .. } => {
            Some(Propagation::failed(GUARD_CONTROL, &secured.said()))
        }
        crate::seed::run::Secured::Uncontrolled { .. } => None,
    }
}

/// Whether `placed` hands its upstream `secret` in its `upstream.json`.
fn hands_it(placed: &Placed, secret: &str) -> bool {
    placed.upstream.values().any(|named| named == secret)
}

/// How far a write reached `service`: updated, or failed with why.
fn reached(service: &str, failed: Option<String>) -> Propagation {
    match failed {
        None => Propagation::updated(service),
        Some(why) => Propagation::failed(service, &why),
    }
}

#[cfg(test)]
mod tests;
