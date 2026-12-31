//! Which logs a bundle takes, and what it takes of them.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::bundle::people;
use crate::error::codes::bundle::BUNDLE_UNCONFIRMED;
use crate::error::{Diagnose as _, Problem, Remedy, State};
use crate::ports::docker::LogQuery;

/// The logs, bounded and stated.
///
/// Bounded because a bundle is something somebody attaches to a post, and stated because
/// an extract that does not say what it is an extract of reads as the whole story. Allowed
/// to fail like every other source: a machine whose engine will not answer still has a
/// diagnosis and a configuration worth reading, and it is the engine not answering that
/// the bundle is most likely being asked for.
///
/// Of `services` alone: the log of any other is not read at all. A line about what is played
/// goes into none of them but one the operator added.
pub(super) async fn read(
    ctx: &Ctx,
    services: &BTreeMap<String, bool>,
    lines: u32,
) -> Result<String, Box<Problem>> {
    if services.is_empty() {
        return Ok(String::new());
    }
    let named: Vec<String> = services.keys().cloned().collect();
    let mut arriving = crate::app::engine::logs(ctx, &[], &named, LogQuery::recent(lines)).await?;
    let mut held = Vec::new();
    while let Some(line) = arriving.recv().await {
        let added = services.get(&line.service).copied();
        if added.is_some_and(|added| added || !people::plays(&line.line)) {
            held.push(crate::logs::attributed(&line.service, &line.line));
        }
    }
    Ok(held.join("\n"))
}

/// Which logs a bundle takes.
#[derive(Default)]
pub(super) struct Taking {
    /// Each service whose log is read, and whether its operator added it.
    pub(super) services: BTreeMap<String, bool>,
    /// Each whose log stays out, and what it may say.
    pub(super) left_out: Vec<people::Log>,
    /// Each whose log the operator added, and what it may say.
    pub(super) added: Vec<people::Log>,
    /// Each service named that has no log left out.
    pub(super) absent: Vec<String>,
    /// Why the engine did not say which services it holds, where it did not.
    pub(super) unread: Option<Box<Problem>>,
}

/// Which logs of the services the engine holds a bundle takes, those `asked` for by name
/// among them.
pub(super) async fn taking(ctx: &Ctx, manifest: Option<&Manifest>, asked: &[String]) -> Taking {
    let register = crate::app::plugins::read(ctx).ok();
    let installed = register.as_ref().map_or(&[][..], |one| one.installed());
    let filled = people::filled(manifest, installed);
    let mut taking = Taking::default();
    let running = match ctx.seams.engine.list(&ctx.settings.project).await {
        Ok(running) => running,
        Err(err) => {
            taking.unread = Some(Box::new(err.problem()));
            Vec::new()
        }
    };
    let services: BTreeSet<String> = running
        .into_iter()
        .map(|container| container.service)
        .collect();
    for service in &services {
        let named = asked.contains(service);
        match people::left_out(service, &filled) {
            Some(log) if named => {
                taking.services.insert(service.clone(), true);
                taking.added.push(log);
            }
            Some(log) => taking.left_out.push(log),
            None => {
                taking.services.insert(service.clone(), false);
            }
        }
    }
    let added = |service: &String| taking.added.iter().any(|log| log.service == *service);
    taking.absent = asked.iter().filter(|one| !added(one)).cloned().collect();
    taking
}

/// Refuse to add a log that may say who did what where that was not confirmed, saying of each
/// of `services` what it may hold.
pub(crate) async fn unagreed(ctx: &Ctx, services: &[String]) -> Problem {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let taking = taking(ctx, manifest.as_ref(), services).await;
    let mut said: Vec<String> = taking
        .added
        .iter()
        .map(|log| format!("{} may say {}", log.service, log.may_say))
        .collect();
    said.extend(
        taking
            .absent
            .iter()
            .map(|asked| format!("no log of {asked} is left out")),
    );
    Problem::new(
        BUNDLE_UNCONFIRMED,
        "Adding a log that may say who in the household did what has to be confirmed",
        "A bundle is a thing people post in public, and such a log is left out of it because of what it may say of the people in your household. Adding one puts that in the file, so it takes saying twice.",
        Remedy::new("Run it again with --confirm if you meant it"),
    )
    .in_state(State::Guided)
    .with_detail(said.join("; "))
}
