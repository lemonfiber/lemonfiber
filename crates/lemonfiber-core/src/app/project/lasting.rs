//! The network of a VPN guard, closed from its first moment and opened by the guard's own last
//! rules: whether the engine takes that asked before a start writes the project, the rules
//! laid beside it, and whether they stood asked after.
//!
//! Each family of addresses is asked in one run of the guard's own image on no network, with
//! no capability but `NET_ADMIN` and the kernel settings its network is given. After a start
//! the fence image says, from inside the guard's network, whether the engine's own resolver
//! is refused: the last of the rules, so where it stands the guard ran them all.

use std::collections::BTreeMap;
use std::time::Duration;

use lemonfiber_manifest::container::Shape;
use lemonfiber_manifest::Manifest;
use lemonfiber_ports::docker::Container;

use super::super::Ctx;
use super::converging::running;
use super::fencing::{engine, kept_each};
use crate::app::engine::registry::one_off;
use crate::error::codes::stack::GUARD_UNCLOSED;
use crate::error::{Diagnose, Problem};
use crate::fence::asking::{ran, unanswered, MEMORY};
use crate::fence::lasting::{source, Family, Lifts, DIRECTORY, LIFTS_HELD};
use crate::fence::RESOLVER;
use crate::plugin::Installed;
use crate::ports::program::{Ended, Joined, Run};
use crate::project::entry::{granted, DROPPED, PROCESSES, SECURITY};
use crate::project::Guard;
use crate::settings::Resolved;
use crate::stack::Failure;
use crate::wiring::Chosen;

/// What runs the script the engine is tried with, in the guard's own image.
const SHELL: &str = "/bin/sh";

/// How long the engine is given to try one family.
const WITHIN: Duration = Duration::from_secs(60);

/// The most of what a try writes that is read.
const READ_AT_MOST: usize = 4096;

/// How long between two askings of a guard whose last rules do not stand yet.
const PAUSE: Duration = Duration::from_secs(1);

/// The exit the fence image answers with where the resolver is not refused.
const OPEN: i64 = 1;

/// Have the engine try, for each of `guards`, the images of the guards that read their last
/// rules from a file, whether it takes a network closed over each family, keeping each
/// answer where the project reads it; say why they are not kept, where they are not. A
/// rehearsal neither asks nor keeps.
pub(super) async fn readied(ctx: &Ctx, guards: &[String]) -> Option<String> {
    if ctx.dry_run || guards.is_empty() {
        return None;
    }
    let directory = super::directory(ctx)?;
    let mut shown = BTreeMap::new();
    for image in guards {
        let lifts = Lifts {
            four: taken(ctx, image, Family::Four).await,
            six: taken(ctx, image, Family::Six).await,
        };
        shown.insert(image.clone(), lifts);
    }
    kept_each(&directory.join(LIFTS_HELD), &shown).err()
}

/// Whether a container of the guard's `image` starts closed over `family` and takes the rule
/// that opens it. A try that gives no answer is read as not taken.
async fn taken(ctx: &Ctx, image: &str, family: Family) -> bool {
    let engine = engine(ctx);
    let run = Run {
        image: image.to_owned(),
        program: Some(SHELL.to_owned()),
        args: vec!["-c".to_owned(), family.trying()],
        env: Vec::new(),
        handed: None,
        user: None,
        security_opt: SECURITY.map(str::to_owned).to_vec(),
        cap_drop: DROPPED.map(str::to_owned).to_vec(),
        cap_add: granted(Some(Shape::EgressGuard))
            .map(str::to_owned)
            .collect(),
        sysctls: family
            .closing()
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        devices: Vec::new(),
        tmpfs: std::collections::BTreeMap::new(),
        pids_limit: i64::from(PROCESSES),
        read_only: false,
        memory: Some(MEMORY),
        bound: None,
        within: WITHIN,
        read_at_most: READ_AT_MOST,
        network: Joined::Nothing,
        pull: engine.fetching.is_some(),
    };
    one_off(engine.program, engine.fetching, &run)
        .await
        .is_ok_and(|ran| {
            ran.ended == Ended::Exited(0)
                && String::from_utf8(ran.stdout).is_ok_and(|said| crate::fence::holds(&said))
        })
}

/// What the engine was last shown to take for each guard's image.
pub(crate) fn answered(ctx: &Ctx) -> BTreeMap<String, Lifts> {
    super::held_as(ctx, LIFTS_HELD)
        .and_then(|held| serde_json::from_str(&held).ok())
        .unwrap_or_default()
}

/// Write each set of last rules the project `text` mounts into its file, before the project
/// itself is written.
///
/// # Errors
///
/// Where one cannot be written.
pub(super) fn laid(ctx: &Ctx, text: &str) -> Result<(), Failure> {
    let directory = super::directory(ctx).ok_or(Failure::NowhereToWrite)?;
    for lifts in Lifts::every() {
        let file = lifts.file();
        if !text.contains(&source(&file)) {
            continue;
        }
        let target = directory.join(DIRECTORY).join(&file);
        std::fs::create_dir_all(directory.join(DIRECTORY))
            .and_then(|()| {
                crate::within::write_unlinked(
                    ctx.seams.confined.as_ref(),
                    &target,
                    &directory,
                    lifts.rules().as_bytes(),
                )
            })
            .map_err(|why| Failure::NotWritten {
                path: target,
                reason: why.to_string(),
            })?;
    }
    Ok(())
}

/// Each VPN guard the project written now from `manifest` and what is installed here holds.
pub(crate) fn here(ctx: &Ctx, manifest: &Manifest) -> Vec<Guard> {
    let register = crate::app::plugins::read_or_empty(ctx);
    super::current(ctx, manifest, register.installed()).guards
}

/// Whether the last rules of each guard that reads them from a file stand, of those running
/// and `addressed` or with a service of `addressed` inside them, asked again for as long as
/// `patience`.
///
/// # Errors
///
/// The first guard whose rules do not, or that could not be asked, with why.
pub(crate) async fn stood(
    ctx: &Ctx,
    manifest: &Manifest,
    addressed: &[String],
    patience: Duration,
) -> Result<(), Box<Problem>> {
    let image = lemonfiber_bundled::FENCE.unwrap_or_default();
    let guards: Vec<Guard> = here(ctx, manifest)
        .into_iter()
        .filter(|guard| guard.last_rules.is_some())
        .filter(|guard| {
            addressed.contains(&guard.service)
                || guard.inside.iter().any(|one| addressed.contains(one))
        })
        .collect();
    if guards.is_empty() {
        return Ok(());
    }
    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_err(|err| Box::new(err.problem()))?;
    for guard in &guards {
        let up = containers
            .iter()
            .find(|one| one.service == guard.service && running(one));
        if let Some(container) = up {
            refusing(ctx, image, (guard, container), patience).await?;
        }
    }
    Ok(())
}

/// Ask from inside the network of `container`, which is `guard`'s, whether the engine's own
/// resolver is refused there, again for as long as `patience`.
///
/// # Errors
///
/// The refusal of the start, with why it is not.
async fn refusing(
    ctx: &Ctx,
    image: &str,
    (guard, container): (&Guard, &Container),
    patience: Duration,
) -> Result<(), Box<Problem>> {
    let deadline = ctx.seams.clock.now() + patience;
    loop {
        let why = match asked(ctx, image, &container.id).await {
            Ok(()) => return Ok(()),
            Err(why) => why,
        };
        if ctx.seams.clock.now() >= deadline {
            return Err(Box::new(unclosed(guard, &why)));
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// Whether the fence `image`, run joined to the network of `container`, says the engine's own
/// resolver is refused there.
///
/// # Errors
///
/// What it said instead, or why it said nothing.
async fn asked(ctx: &Ctx, image: &str, container: &str) -> Result<(), String> {
    let what = "whether the engine's own resolver is refused in the guard's network";
    let joined = Joined::Namespace(container.to_owned());
    let ran = ran(
        engine(ctx),
        image,
        &[RESOLVER],
        (joined, None),
        (&[], MEMORY),
        what,
    )
    .await?;
    match ran.ended {
        Ended::Exited(0) => Ok(()),
        Ended::Exited(OPEN) => Err(format!(
            "asked {what}, the engine answered: {}",
            String::from_utf8_lossy(&ran.stdout).trim()
        )),
        ended => Err(unanswered(ended, what)),
    }
}

/// The refusal of a start whose `guard` did not run its last rules, or was not shown to.
fn unclosed(guard: &Guard, why: &str) -> Problem {
    let file = guard.last_rules.as_deref().unwrap_or_default();
    Problem::declared(
        GUARD_UNCLOSED,
        format!(
            "{} was not shown to run the last rules lemonfiber hands it in {file}, so nothing \
             was started inside its network",
            guard.service
        ),
    )
    .with_detail(why.to_owned())
}

/// Each VPN guard the services inside are held back from by the program they wait behind
/// alone, in words naming it and why; a guard on a network whose addresses the engine did not
/// say is read as having an IPv6 one.
pub(crate) async fn alone(ctx: &Ctx, manifest: &Manifest) -> Vec<String> {
    said_alone(ctx, here(ctx, manifest)).await
}

/// [`alone`], of each guard running among `containers`.
pub(crate) async fn running_alone(
    ctx: &Ctx,
    manifest: &Manifest,
    containers: &[Container],
) -> Vec<String> {
    let up = |guard: &Guard| {
        containers
            .iter()
            .any(|one| one.service == guard.service && running(one))
    };
    said_alone(ctx, here(ctx, manifest).into_iter().filter(up).collect()).await
}

/// Each VPN guard services run inside once `chosen` settles who fills what, whose manifest does
/// not say where it reads its last rules, in words naming it and what that leaves open.
pub(crate) fn unruled(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
) -> Vec<String> {
    let resolved = Resolved::of(ctx, Some(manifest), installed);
    super::generated(manifest, installed, chosen, &resolved)
        .guards
        .iter()
        .filter(|guard| guard.last_rules.is_none() && !guard.inside.is_empty())
        .map(|guard| crate::project::unruled(&guard.service))
        .collect()
}

/// What is said of each of `guards` by [`alone`].
async fn said_alone(ctx: &Ctx, guards: Vec<Guard>) -> Vec<String> {
    if guards.iter().all(|guard| guard.inside.is_empty()) {
        return Vec::new();
    }
    let networks = ctx.seams.networks.networks(&ctx.settings.project).await;
    guards
        .iter()
        .filter_map(|guard| {
            let six = networks.as_ref().map_or(true, |held| {
                held.iter()
                    .any(|one| one.six && guard.networks.contains(&one.declared))
            });
            guard.alone(six)
        })
        .collect()
}

#[cfg(test)]
mod tests;
