//! The loop a start waits in, and the account it gives when the wait runs out.
//!
//! Compose's own narration stops the moment the containers exist, which is the moment
//! this begins: a service that is running is not yet a service that answers, and the
//! difference is minutes the operator would otherwise spend wondering whether the
//! command has hung. What the wait *says* while it waits is decided next door; this is
//! the waiting itself, and what it reports when the services never settle.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use super::super::Ctx;
use super::recreated::Containers;
use super::waiting;
use crate::docker::{condition, survey_beside, unsettled, Service};
use crate::error::Problem;
use crate::error::{Diagnose, Remedy, State};
use crate::model::{LifecycleReport, Waiting};
use crate::ports::docker::{LogLine, LogQuery};
use crate::stack::compose::Action;

/// How often the engine is asked whether anything has changed.
const POLL: std::time::Duration = std::time::Duration::from_millis(500);

/// Wait until every service has settled, or until patience runs out.
///
/// Polls rather than subscribes to engine events, because the question is about
/// the whole set rather than about any one container, and re-reading nineteen
/// summaries twice a second costs less than the machinery for correlating an
/// event stream back into the same answer.
/// The manifest is handed in rather than read again. Whoever is waiting has
/// already resolved and validated it to know what to start, and reading it a
/// second time would add a way for this to fail that cannot happen — a failure
/// no test can reach is a failure nobody has checked the wording of.
///
/// What it is waiting for is said as it waits, through the narrator the surface
/// supplied. Compose's own narration stops the moment the containers exist, and
/// that is the moment this begins — so without it the operator meets minutes of
/// silence exactly where they have most reason to think the command has hung.
///
/// A service the start did not address that has no container, or a stopped one, is not waited
/// for: nothing is going to start it. Nor is one of `held`, held back until the operator gives
/// what it needs to start, which the start does not start.
async fn settle(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    profiles: &[String],
    (addressed, held, halted): (&[String], &[Waiting], &BTreeSet<String>),
) -> Result<Vec<Service>, Box<Problem>> {
    let began = ctx.seams.clock.now();
    let deadline = began + ctx.patience;
    // How much of the wait has already been spoken for, which is what keeps the
    // narration on its own interval rather than on the poll's.
    let mut spoken = 0;
    let beside = crate::app::plugins::read_beside(ctx, manifest);

    loop {
        let containers = ctx
            .seams
            .engine
            .list(&ctx.settings.project)
            .await
            .map_err(|err| Box::new(err.problem()))?;
        let surveyed = started_here(
            survey_beside(
                manifest,
                &beside,
                profiles,
                &containers,
                &super::halted::load(ctx),
                ctx.settings.supported(),
            ),
            (addressed, held, &beside.replaced),
        );
        let services = crate::app::project::awaiting::marked(ctx, surveyed).await;

        let waiting: Vec<String> = unsettled(&services)
            .into_iter()
            .filter(|service| {
                !matches!(
                    service.state,
                    crate::docker::State::Absent | crate::docker::State::Stopped
                ) || addressed.contains(&service.id)
            })
            .filter(|service| !held.iter().any(|one| one.service == service.id))
            .filter(|service| !halted.contains(&service.id))
            .map(|service| service.id.clone())
            .collect();
        if waiting.is_empty() {
            return Ok(services);
        }

        // Checked after the survey rather than before it, so a patience of zero
        // still reports what it saw rather than reporting nothing at all.
        let now = ctx.seams.clock.now();
        if now >= deadline {
            crate::autostart::run::fell_short(ctx, &waiting);
            let gone: Vec<String> = services
                .iter()
                .filter(|service| {
                    service.state == crate::docker::State::Absent && waiting.contains(&service.id)
                })
                .map(|service| service.id.clone())
                .collect();
            let guards = guards_of(&services, &waiting);
            return Err(Box::new(
                never_settled(ctx, manifest, &waiting, (&gone, &guards)).await,
            ));
        }

        // Read from the same clock the deadline is, so what a line says about how
        // far into the budget it is agrees with when the budget actually runs out.
        let waited = now.duration_since(began).unwrap_or_default();
        if let Some(line) = waiting::due(&waiting, waited, ctx.patience, &mut spoken) {
            ctx.narrator.say(&line).await;
        }

        tokio::time::sleep(POLL).await;
    }
}

/// `services` without each of `replaced`, which a choice of filler took out of its form, but
/// for one `addressed` by name, and without each of `held` the engine holds no container for:
/// it was not started, and is named among what waits rather than as a service that fell short.
fn started_here(
    services: Vec<Service>,
    (addressed, held, replaced): (&[String], &[Waiting], &BTreeSet<String>),
) -> Vec<Service> {
    services
        .into_iter()
        .filter(|service| addressed.contains(&service.id) || !replaced.contains(&service.id))
        .filter(|service| {
            service.state != crate::docker::State::Absent
                || !held.iter().any(|one| one.service == service.id)
        })
        .collect()
}

/// What the operator loses while these services are not running, in the stack's own
/// words.
///
/// Read from the manifest's `without_it` rather than described here, for the reason
/// the closure is computed rather than hardcoded: a stack that adds a service should
/// not need a lemonfiber release to be able to say what its absence costs. A service
/// the manifest does not describe contributes nothing rather than a placeholder — an
/// empty sentence is better than a wrong one.
pub(crate) fn costs(manifest: &lemonfiber_manifest::Manifest, waiting: &[String]) -> String {
    let said: Vec<String> = manifest
        .services
        .iter()
        .filter(|service| waiting.contains(&service.id))
        .filter(|service| !service.without_it.is_empty())
        .map(|service| format!("{} — {}", service.id, service.without_it))
        .collect();

    if said.is_empty() {
        return String::new();
    }
    format!("What that costs, while it lasts: {}.", said.join("; "))
}

/// Each guard the services of `waiting` wait for, where every one of them waits for one.
fn guards_of(services: &[Service], waiting: &[String]) -> Vec<String> {
    let held: Vec<&Service> = services
        .iter()
        .filter(|service| waiting.contains(&service.id))
        .collect();
    if held
        .iter()
        .any(|service| service.state != crate::docker::State::AwaitingGuard)
    {
        return Vec::new();
    }
    let guards: BTreeSet<String> = held
        .iter()
        .flat_map(|service| service.depends_on.iter().cloned())
        .collect();
    guards.into_iter().collect()
}

/// What to tell an operator whose stack did not finish starting, naming apart each of
/// `gone`, the services the engine holds no container for, since those did not fail to
/// start so much as stop existing, and first of all `guards`, where all that is missing waits
/// for those.
///
/// The services' own recent output is attached, because the explanation is
/// almost always in it and an operator who has to go and find it has been given
/// a fault report rather than a diagnosis. What each absence costs is said too, so
/// the report is about the operator's evening rather than about a container.
async fn never_settled(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    waiting: &[String],
    (gone, guards): (&[String], &[String]),
) -> Problem {
    let named = waiting.join(", ");
    let summary = if !guards.is_empty() {
        format!(
            "{} did not close its network, so what runs inside it was not started: {named}",
            guards.join(", ")
        )
    } else if gone.len() == waiting.len() {
        format!("{named} is not running: the engine holds no container for it")
    } else {
        format!("{named} did not finish starting")
    };

    // Assembled rather than interpolated, so a stack that says nothing about what a
    // service is for does not leave a gap where its sentence would have been.
    let mut explanation = String::from(
        "The containers were started and never reached a state that counts as running. \
         The rest of the form is still up and was left alone — one service failing to \
         start is not a reason to take down the others.",
    );
    if !gone.is_empty() {
        let _ = write!(
            explanation,
            " The engine holds no container for {} at all: it was asked to start, and its \
             container was removed or never made.",
            gone.join(", ")
        );
    }
    let lost = costs(manifest, waiting);
    if !lost.is_empty() {
        explanation.push(' ');
        explanation.push_str(&lost);
    }
    explanation.push_str("\nWhatever went wrong is usually in their own output, which is below.");

    let problem = Problem::new(
        crate::app::NEVER_SETTLED,
        summary,
        explanation,
        Remedy::new("Look at what the service said, then start it again")
            .with_detail("lemonfiber logs <service>"),
    )
    .in_state(State::Guided);

    // Tagged by service, because this is about several of them at once and a line
    // nobody can attribute is a line the operator has to go and place themselves.
    let said: String = lately(ctx, waiting)
        .await
        .iter()
        .fold(String::new(), |mut said, line| {
            said.push_str(&line.service);
            said.push_str(": ");
            said.push_str(&line.line);
            said.push('\n');
            said
        });

    if said.is_empty() {
        return problem;
    }
    problem.with_detail(said)
}

/// The last few lines these services wrote, or nothing where the engine will not
/// say.
///
/// Lines rather than text, so a caller decides how they read: a report about
/// several services tags each line with the one that wrote it, and a report already
/// naming one service would only be repeating itself.
///
/// An engine that will not open the stream falls back to one that is already
/// finished, so the reading has no second shape. There is nothing useful to say
/// about output that cannot be read which the report it is attached to does not
/// already say.
pub(crate) async fn lately(ctx: &Ctx, services: &[String]) -> Vec<LogLine> {
    let (closed, silent) = tokio::sync::mpsc::channel(1);
    drop(closed);

    let query = LogQuery::last_words();
    let mut lines = ctx
        .seams
        .engine
        .logs(&ctx.settings.project, services, query)
        .await
        .unwrap_or(silent);

    let mut said = Vec::new();
    while let Some(line) = lines.recv().await {
        said.push(line);
    }
    said
}

/// Where `service`'s container stands and the last lines it wrote, as a clause said after
/// why it could not be asked: nothing where the engine will not say.
pub(crate) async fn standing(ctx: &Ctx, service: &str) -> String {
    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .unwrap_or_default();
    let state = containers
        .iter()
        .find(|container| container.service == service)
        .map_or_else(
            || "it has no container".to_owned(),
            |container| format!("its container is {:?}", container.lifecycle).to_lowercase(),
        );
    let said: Vec<String> = lately(ctx, &[service.to_owned()])
        .await
        .into_iter()
        .map(|line| line.line)
        .collect();
    if said.is_empty() {
        format!("; {state}")
    } else {
        format!("; {state}, and it last said: {}", said.join(" | "))
    }
}

/// Wait for what was started to be usable, and record what it came to.
///
/// Shared rather than written twice, because anything that starts services owes the
/// operator the same wait: bringing a form up and switching to one differ in what
/// they start and not at all in what "started" has to mean before it is said. What is
/// waited for is what the start `addressed`, and whatever else has a container, and then
/// each service whose container is another than `before` held, until it answers. Each
/// service held back or owed a proof is first-started before that, each part claimed as
/// soon as it is ready, and none it stopped again is waited on.
pub(crate) async fn settled_into(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    report: &mut LifecycleReport,
    (action, addressed, before): (&Action, &[String], &Containers),
) -> Result<(), Box<Problem>> {
    crate::app::project::behind::rejoined(ctx, addressed).await;
    let profiles: Vec<String> = report.plan.profiles.iter().cloned().collect();
    let (first, halted) = super::first::halting(ctx, before, addressed).await;
    let waited = (addressed, report.waiting.as_slice(), &halted);
    let settled = settle(ctx, manifest, &profiles, waited).await;
    if let Err(unclosed) =
        crate::app::project::guards_stood(ctx, manifest, addressed, ctx.patience).await
    {
        return Err(super::first::carried(unclosed, &first));
    }
    let settled = match settled {
        Ok(settled) => settled,
        Err(problem) => return Err(super::first::carried(problem, &first)),
    };
    report.guarded_alone = crate::app::project::guards_alone(ctx, manifest).await;
    super::recreated::answered(ctx, manifest, before, &halted).await;
    crate::app::project::programs_unused(ctx).await;
    report.first = first;
    report.condition = Some(condition(&settled));
    report.services = settled;
    let project =
        super::super::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let fillers = super::super::targets::managed_fillers(ctx, manifest, project.as_deref());
    report.secured = crate::seed::run::secured(ctx, &fillers)
        .await
        .as_ref()
        .map(crate::seed::run::Secured::said);
    crate::autostart::run::stood(ctx, action);
    let monitored = crate::seed::run::remonitored(ctx).await;
    report.watched = crate::seed::run::joined(report.watched.take(), monitored);
    let pass = super::super::forwarding::after_start(ctx, manifest).await;
    report.forwarding = pass
        .as_ref()
        .and_then(super::super::forwarding::Pass::sentence);
    report.forwarded = pass
        .as_ref()
        .and_then(super::super::forwarding::Pass::forwarded);
    Ok(())
}

/// Record where a start that did not complete left what it addressed.
///
/// Read once, now, and not waited on: nothing is going to settle, and the operator is
/// owed what did not come back rather than another wait. The plan's profiles hold the
/// services the start addressed and, because a dependency never crosses a profile,
/// every service those depend on — so a download client left created behind a tunnel
/// that never became ready is reported beside that tunnel.
///
/// An engine that will not answer leaves both empty: the start's own failure is
/// already the report, and there is nothing read to put beside it.
///
/// # Errors
///
/// Where a VPN guard the start `addressed` runs and did not run its last rules, which is then
/// why what is inside it did not start.
pub(crate) async fn fell_short_into(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    report: &mut LifecycleReport,
    addressed: &[String],
) -> Result<(), Box<Problem>> {
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return Ok(());
    };
    crate::app::project::guards_stood(ctx, manifest, addressed, std::time::Duration::ZERO).await?;
    let profiles: Vec<String> = report.plan.profiles.iter().cloned().collect();
    let beside = crate::app::plugins::read_beside(ctx, manifest);
    let read = started_here(
        survey_beside(
            manifest,
            &beside,
            &profiles,
            &containers,
            &super::halted::load(ctx),
            ctx.settings.supported(),
        ),
        (addressed, &report.waiting, &beside.replaced),
    );
    let read = crate::app::project::awaiting::marked(ctx, read).await;
    report.guarded_alone = crate::app::project::guards_alone(ctx, manifest).await;
    report.condition = Some(condition(&read));
    report.services = read;
    Ok(())
}

#[cfg(test)]
mod tests;
