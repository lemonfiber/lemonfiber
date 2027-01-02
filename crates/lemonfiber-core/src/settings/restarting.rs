use std::collections::BTreeSet;

use crate::app::Ctx;
use crate::error::Reason;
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
pub(super) fn both(unread: Option<Reason>, unrestarted: Option<Reason>) -> Option<Reason> {
    let said: Vec<Reason> = unread.into_iter().chain(unrestarted).collect();
    (!said.is_empty()).then(|| Reason::all(said))
}

/// The command that starts `service` on what is written for it.
pub(crate) fn starting(service: &str) -> String {
    format!("{} up --service {service}", crate::PRODUCT)
}

/// Why each of `services` running now could not be brought up again on the project a change
/// wrote, or was not since what runs could not be read, where either is so.
pub(crate) async fn restarted_where_running(ctx: &Ctx, services: &[String]) -> Option<Reason> {
    match running(ctx, services).await {
        Ok(running) => restarted(ctx, &running).await,
        Err(why) => Some(why.into()),
    }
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
pub(crate) async fn restarted(ctx: &Ctx, services: &[String]) -> Option<Reason> {
    let brought = brought_up(ctx, services, &[]).await;
    brought
        .err()
        .map(|unrestarted| withheld(ctx, unrestarted.reason()))
}

/// [`restarted`], with what first starting each of `services` came to: each part claimed
/// as soon as it is ready, before the rest is waited on, and none stopped again waited on.
pub(crate) async fn first_started(ctx: &Ctx, services: &[String]) -> (Option<Reason>, FirstStart) {
    let (brought, first) = brought(ctx, services, &[], true).await;
    (
        brought
            .err()
            .map(|unrestarted| withheld(ctx, unrestarted.reason())),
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
            Err(withheld(ctx, said.into()).why())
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
) -> Vec<(String, Reason)> {
    let unrisen: Vec<(String, Reason)> = match brought_up(ctx, services, paused).await {
        Ok(()) => Vec::new(),
        Err(Unrestarted::Refused(why)) => services
            .iter()
            .map(|service| (service.clone(), why.clone().into()))
            .collect(),
        Err(Unrestarted::Unrisen(unran)) => unran
            .into_iter()
            .map(|one| (one.service, one.because))
            .collect(),
    };
    unrisen
        .into_iter()
        .map(|(service, why)| (service, withheld(ctx, why)))
        .collect()
}

/// What is said of `service`, stopped or restarted for a change to a file it reads, that did
/// not come up again for `why`, with what starts it.
pub(crate) fn unrisen(service: &str, why: Reason) -> Reason {
    why.led_by("it did not come up again: ")
        .followed_by(&format!("; {} starts it", starting(service)))
}

/// `why`, and beside it each of `down` that did not come up again, by its service.
pub(crate) fn beside(why: impl Into<Reason>, down: Vec<(String, Reason)>) -> Reason {
    Reason::all(std::iter::once(why.into()).chain(down.into_iter().map(fallen)))
}

/// One service that did not come up again, named before why.
pub(crate) fn fallen((service, why): (String, Reason)) -> Reason {
    unrisen(&service, why).led_by(&format!("{service}: "))
}

/// `why`, with each value the secret store holds withheld from the words the services and the
/// engine wrote into it.
fn withheld(ctx: &Ctx, why: Reason) -> Reason {
    let held = crate::app::engine::first::withheld::held(ctx);
    why.worded(&|words| crate::app::engine::first::withheld::text(held.as_deref(), words))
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
    pub(crate) fn reason(&self) -> Reason {
        match self {
            Self::Refused(because) => because.clone().into(),
            Self::Unrisen(unran) => Reason::all(unran.iter().map(|one| {
                one.because
                    .clone()
                    .led_by(&format!("{} did not come up: ", one.service))
            })),
        }
    }
}

/// `services` brought up again on the project a change wrote, and each of them the engine
/// created again, with each of `started` just before, waited on until it is healthy and
/// answers.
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
    if !kept.is_empty() {
        if let Err(why) = ran(ctx, kept).await {
            let first = claimed(ctx, &before, services, claiming).await.0;
            return (Err(Unrestarted::Refused(why)), first);
        }
        crate::app::project::behind::rejoined(ctx, services).await;
    }
    let (first, halted) = claimed(ctx, &before, services, claiming).await;
    let manifest = match ctx.stack.manifest() {
        Ok(manifest) => manifest,
        Err(failure) => {
            let why = format!("whether they came up could not be asked: {failure}");
            return (Err(Unrestarted::Refused(why)), first);
        }
    };
    let patience = crate::patience::RESTART;
    let unran =
        crate::app::engine::came_up_within(ctx, &manifest, &before, started, patience, &halted)
            .await;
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
    let command = crate::app::project::without(ctx, &invocation.command);
    let said = match crate::app::engine::registry::ran(ctx.narrator.as_ref(), &|| {
        ctx.seams.runner.run(&command)
    })
    .await
    {
        Ok(output) if output.succeeded() => Ok(()),
        Ok(refused) => Err(format!(
            "the container engine would not recreate them: {}",
            refused.stderr.trim()
        )),
        Err(why) => Err(why.to_string()),
    };
    for left in ctx.carrying.left() {
        ctx.narrator.say(&left.said()).await;
    }
    crate::app::engine::halted::after(ctx, &action, &invocation.addressed, Vec::new()).await;
    said
}
