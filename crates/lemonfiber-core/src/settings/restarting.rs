use std::collections::BTreeSet;

use crate::app::Ctx;
use crate::model::{FirstStart, Unran};
use crate::ports::docker::{Failure, Lifecycle};
use crate::stack::compose::Action;

/// What is said where the engine would not say what runs.
pub(crate) fn unread(why: &Failure) -> String {
    format!("what runs could not be read: {why}")
}

/// What is said of `service`, whose file a new value was written into, where `why` it is not
/// known whether it runs on the old one.
pub(crate) fn unseen(service: &str, why: &str) -> String {
    format!(
        "it may still run on the old value: {why}; {} up --service {service} starts it on the \
         new one",
        crate::PRODUCT
    )
}

/// Each of `services` running now.
///
/// # Errors
///
/// Why what runs could not be read.
pub(crate) async fn running(ctx: &Ctx, services: &[String]) -> Result<Vec<String>, String> {
    if services.is_empty() {
        return Ok(Vec::new());
    }
    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_err(|why| unread(&why))?;
    Ok(services
        .iter()
        .filter(|service| {
            containers.iter().any(|container| {
                container.service == **service && container.lifecycle == Lifecycle::Running
            })
        })
        .cloned()
        .collect())
}

/// Each of `services` running now; or none, with why what runs could not be read and what
/// starts each on a value written now.
pub(super) async fn reading(ctx: &Ctx, services: &[String]) -> (Vec<String>, Option<String>) {
    match running(ctx, services).await {
        Ok(running) => (running, None),
        Err(why) => (Vec::new(), Some(unknowing(services, &why))),
    }
}

/// What is said of `services`, each of which reads a value written now, where `why` it is not
/// known which of them run.
pub(crate) fn unknowing(services: &[String], why: &str) -> String {
    let commands: Vec<String> = services.iter().map(|service| starting(service)).collect();
    format!(
        "{why}, so {} may go on without the new value until started again: {}",
        services.join(", "),
        commands.join(", ")
    )
}

/// `unread`, why what runs could not be read, and `unrestarted`, why what was addressed did not
/// come up, as one.
pub(super) fn both(unread: Option<String>, unrestarted: Option<String>) -> Option<String> {
    let said: Vec<String> = unread.into_iter().chain(unrestarted).collect();
    (!said.is_empty()).then(|| said.join("; "))
}

/// The command that starts `service` on what is written for it.
pub(crate) fn starting(service: &str) -> String {
    format!("{} up --service {service}", crate::PRODUCT)
}

/// Why each of `services` running now could not be brought up again on the project a change
/// wrote, or was not since what runs could not be read, where either is so.
pub(crate) async fn restarted_where_running(ctx: &Ctx, services: &[String]) -> Option<String> {
    match running(ctx, services).await {
        Ok(running) => restarted(ctx, &running).await,
        Err(why) => Some(why),
    }
}

/// [`restarted_where_running`], for services an access was taken from: one whose data location
/// is not there is stopped instead and left stopped, since it would go on with what was taken.
pub(crate) async fn restarted_or_left_stopped(ctx: &Ctx, services: &[String]) -> Option<String> {
    let running = match running(ctx, services).await {
        Ok(running) => running,
        Err(why) => return Some(why),
    };
    let (starting, down) = left_stopped(ctx, &running, &[]).await;
    let said: Vec<String> = restarted(ctx, &starting)
        .await
        .into_iter()
        .chain(
            down.iter()
                .map(|(service, why)| format!("{service}: {why}")),
        )
        .collect();
    (!said.is_empty()).then(|| said.join("; "))
}

/// Each of `services` that may start, and each that may not since the data location it mounts
/// is not there, with what is said of it: stopped now, but for each of `stopped`, which is
/// already.
pub(crate) async fn left_stopped(
    ctx: &Ctx,
    services: &[String],
    stopped: &[String],
) -> (Vec<String>, Vec<(String, String)>) {
    let mounting = crate::app::engine::grounded::mounting(ctx, services);
    let Err(refused) = crate::app::engine::grounded::over(ctx, &mounting).await else {
        return (services.to_vec(), Vec::new());
    };
    let (down, standing): (Vec<String>, Vec<String>) = mounting
        .into_iter()
        .partition(|service| stopped.contains(service));
    let kept = if standing.is_empty() {
        Ok(())
    } else {
        paused(ctx, &standing).await
    };
    let starting = services
        .iter()
        .filter(|service| !down.contains(service) && !standing.contains(service))
        .cloned()
        .collect();
    let left = |service: String| {
        let said = format!(
            "it is stopped, and stays so: {}; {} up --service {service} starts it once that is \
             put right",
            refused.summary,
            crate::PRODUCT
        );
        (service, said)
    };
    let mut said: Vec<(String, String)> = down.into_iter().map(left).collect();
    said.extend(standing.into_iter().map(|service| match &kept {
        Ok(()) => left(service),
        Err(why) => {
            let why = format!("{}, and it could not be stopped: {why}", refused.summary);
            let unseen = unseen(&service, &why);
            (service, unseen)
        }
    }));
    (starting, said)
}

pub(crate) async fn listed(ctx: &Ctx) -> Vec<String> {
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return Vec::new();
    };
    containers
        .into_iter()
        .filter(|container| container.lifecycle == Lifecycle::Running)
        .map(|container| container.service)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Why `services` could not be brought up again on the project a change wrote, where
/// they could not.
pub(crate) async fn restarted(ctx: &Ctx, services: &[String]) -> Option<String> {
    let brought = brought_up(ctx, services, &[]).await;
    brought.err().map(|unrestarted| withheld(ctx, &unrestarted))
}

/// [`restarted`], with what first starting each of `services` came to: each part claimed
/// as soon as it is ready, before the rest is waited on, and none stopped again waited on.
pub(crate) async fn first_started(ctx: &Ctx, services: &[String]) -> (Option<String>, FirstStart) {
    let (brought, first) = brought(ctx, services, &[], true).await;
    (
        brought.err().map(|unrestarted| withheld(ctx, &unrestarted)),
        first,
    )
}

/// `services` stopped where they run, for a change to be written while none of them can
/// write over it. What stopped is the caller's to start again, by [`resumed`].
///
/// # Errors
///
/// Why not, where the engine would not stop them.
pub(crate) async fn paused(ctx: &Ctx, services: &[String]) -> Result<(), String> {
    let action = Action::Stop(services.to_vec());
    let invocation = crate::app::engine::invocation_proving(ctx, &action)
        .await
        .map_err(|problem| problem.summary)?;
    match ctx.seams.runner.run(&invocation.command).await {
        Ok(output) if output.succeeded() => Ok(()),
        Ok(refused) => {
            let why = refused.stderr.trim();
            let said = format!("the container engine would not stop them: {why}");
            Err(withheld(ctx, &Unrestarted::Refused(said)))
        }
        Err(why) => Err(why.to_string()),
    }
}

/// `services` brought up on the project as it is written, each of `paused` among them
/// started again, and each waited on: each that did not come up, with why.
pub(crate) async fn resumed(
    ctx: &Ctx,
    services: &[String],
    paused: &[String],
) -> Vec<(String, String)> {
    let unrisen: Vec<(String, String)> = match brought_up(ctx, services, paused).await {
        Ok(()) => Vec::new(),
        Err(Unrestarted::Refused(why)) => services
            .iter()
            .map(|service| (service.clone(), why.clone()))
            .collect(),
        Err(Unrestarted::Unrisen(unran)) => unran
            .into_iter()
            .map(|one| (one.service, one.because))
            .collect(),
    };
    let held = crate::app::engine::first::withheld::held(ctx);
    unrisen
        .into_iter()
        .map(|(service, why)| {
            let said = crate::app::engine::first::withheld::text(held.as_deref(), &why);
            (service, said)
        })
        .collect()
}

/// What is said of `service`, stopped or restarted for a change to a file it reads, that did
/// not come up again for `why`, with what starts it.
pub(crate) fn unrisen(service: &str, why: &str) -> String {
    format!(
        "it did not come up again: {why}; {} up --service {service} starts it",
        crate::PRODUCT
    )
}

/// What `unrestarted` says, with each value the secret store holds withheld from the
/// words the services and the engine wrote into it.
fn withheld(ctx: &Ctx, unrestarted: &Unrestarted) -> String {
    let held = crate::app::engine::first::withheld::held(ctx);
    crate::app::engine::first::withheld::text(held.as_deref(), &unrestarted.said())
}

/// Why a restart did not bring its services up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unrestarted {
    /// The restart was refused before or as it ran, for every service it named.
    Refused(String),
    /// The restart ran, and these services did not come up, each with why.
    Unrisen(Vec<Unran>),
}

impl Unrestarted {
    /// What it comes to, in one sentence naming each service.
    pub(crate) fn said(&self) -> String {
        match self {
            Self::Refused(because) => because.clone(),
            Self::Unrisen(unran) => unran
                .iter()
                .map(|one| format!("{} did not come up: {}", one.service, one.because))
                .collect::<Vec<_>>()
                .join("; "),
        }
    }
}

/// `services` brought up again on the project a change wrote, and each of them the engine
/// created again, with each of `started` just before, waited on until it is healthy and
/// answers, all of them together no longer than a restart may take.
///
/// # Errors
///
/// [`Unrestarted`], where the restart was refused or a service did not come up.
pub(crate) async fn brought_up(
    ctx: &Ctx,
    services: &[String],
    started: &[String],
) -> Result<(), Unrestarted> {
    brought(ctx, services, started, false).await.0
}

/// [`brought_up`], and where `claiming`, the first start of `services` run once they are
/// started and before any is waited on.
async fn brought(
    ctx: &Ctx,
    services: &[String],
    started: &[String],
    claiming: bool,
) -> (Result<(), Unrestarted>, FirstStart) {
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    let scheduled = crate::scheduled::of(ctx, &installed);
    let (owed, kept): (Vec<String>, Vec<String>) = services
        .iter()
        .cloned()
        .partition(|service| scheduled.iter().any(|one| one.service == *service));
    crate::app::scheduled::owe(ctx, &installed, Some(&owed));
    if kept.is_empty() && started.is_empty() && !claiming {
        return (Ok(()), FirstStart::default());
    }
    let before = crate::app::engine::Containers::read(ctx).await;
    let again = !kept.is_empty();
    if again {
        if let Err(why) = ran(ctx, kept).await {
            let first = claimed(ctx, &before, services, claiming).await.0;
            return (Err(Unrestarted::Refused(why)), first);
        }
    }
    let restart = crate::patience::RESTART.longest();
    let whole = if claiming {
        restart.max(ctx.patience)
    } else {
        restart
    };
    let bounded = if again {
        crate::app::project::behind::bounded(ctx, services, whole).await
    } else {
        ctx.bounded(whole)
    };
    let ctx: &Ctx = &bounded;
    let (first, halted) = claimed(ctx, &before, services, claiming).await;
    let manifest = match ctx.stack.manifest() {
        Ok(manifest) => manifest,
        Err(failure) => {
            let why = format!("whether they came up could not be asked: {failure}");
            return (Err(Unrestarted::Refused(why)), first);
        }
    };
    let unran = crate::app::engine::came_up_within(ctx, &manifest, &before, started, &halted).await;
    if unran.is_empty() {
        (Ok(()), first)
    } else {
        (Err(Unrestarted::Unrisen(unran)), first)
    }
}

/// What first starting `services` came to, and what it stopped again, where `claiming`;
/// nothing otherwise.
async fn claimed(
    ctx: &Ctx,
    before: &crate::app::engine::Containers,
    services: &[String],
    claiming: bool,
) -> (FirstStart, BTreeSet<String>) {
    if claiming {
        crate::app::engine::first::halting(ctx, before, services).await
    } else {
        (FirstStart::default(), BTreeSet::new())
    }
}

/// `kept` started on the project as it is written, the engine recreating each whose
/// entry moved; why not, where it could not be.
async fn ran(ctx: &Ctx, kept: Vec<String>) -> Result<(), String> {
    crate::app::engine::grounded::over(ctx, &kept)
        .await
        .map_err(|refused| refused.summary)?;
    let action = Action::Start(kept);
    let invocation = crate::app::engine::invocation_proving(ctx, &action)
        .await
        .map_err(|problem| problem.summary)?;
    crate::app::engine::before(ctx, &action, &invocation.addressed)
        .map_err(|refused| refused.summary)?;
    invocation
        .renewal
        .carried_out(ctx)
        .await
        .map_err(|refused| refused.summary)?;
    let launched = crate::app::engine::launching::Launch::of(ctx, &invocation.addressed)
        .tried(&invocation.command)
        .await
        .and_then(crate::app::engine::launching::Launched::whole);
    let said = match launched {
        Err(gone) => Err(gone.summary),
        Ok(Ok(output)) if output.succeeded() => Ok(()),
        Ok(Ok(refused)) => Err(format!(
            "the container engine would not recreate them: {}",
            refused.stderr.trim()
        )),
        Ok(Err(why)) => Err(why.to_string()),
    };
    crate::app::engine::halted::after(ctx, &action, &invocation.addressed).await;
    said
}
