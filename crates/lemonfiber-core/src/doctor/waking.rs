//! Whether each command this machine keeps running still does its work, and whether the
//! stack came back after the last restart.
//!
//! One finding for each command that is installed. Of those that are not, the guard alone is
//! spoken of, as information, since nothing else says what does not happen without it; and
//! the start at boot, where the operator asked for the stack to come back with this machine.
//! Not running is said before late, so a command is warned about once.

use async_trait::async_trait;
use lemonfiber_contract::capabilities::network::egress as guard;
use lemonfiber_contract::capabilities::subtitles::fetch;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::app::command::{Hostable, HOSTABLE};
use crate::app::hosting::judging::{judged, Judged};
use crate::app::hosting::{meant_to_end, settled};
use crate::app::watch::SILENT;
use crate::app::{boot, Ctx};
use crate::error::codes::host::{BOOT_NOT_BACK, JOB_NOT_RUNNING, JOB_NOT_WAKING};
use crate::error::{Problem, Remedy};
use crate::model::{BootOutcome, BootReport, HostedWakes, Hosting, WakesState};
use crate::ports::docker::Lifecycle;

/// What the id of each job's finding begins with, before the job's own name.
pub(super) const HOSTED: &str = "hosting";

/// The heading an operator reads a job's finding under.
const TITLE: &str = "What this machine keeps running does its work";

/// The heading an operator reads the stack's return under.
const RETURNED: &str = "The stack came back after the last restart";

/// Asks the machine about each command it keeps running.
pub(crate) struct WakingCheck {
    /// The machine asked.
    ctx: Ctx,
}

impl WakingCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for WakingCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        kept_running(&self.ctx).await
    }

    fn reports(&self) -> Option<Reported> {
        Some(bundled(HOSTED))
    }
}

/// Asks the machine whether the stack came back after its last restart.
pub(crate) struct ReturnCheck {
    /// The machine asked.
    ctx: Ctx,
}

impl ReturnCheck {
    /// A check of the machine `ctx` is.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for ReturnCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        brought_back(&self.ctx).await
    }

    fn reports(&self) -> Option<Reported> {
        Some(bundled(boot::CHECK))
    }
}

/// One finding for each installed command that wakes on a rhythm.
async fn kept_running(ctx: &Ctx) -> Vec<Finding> {
    let mut found = Vec::new();
    for what in HOSTABLE {
        if let Some(hosting) = installed(ctx, what).await {
            found.extend(finding(ctx, what, hosting).await);
        }
    }
    found.extend(unkept(ctx).await);
    found
}

/// The heading an operator reads what nobody watches under.
const UNKEPT: &str = "What nothing watches over in the background";

/// What does not happen here while the guard is not installed, as information: nothing where
/// there is no data location to guard or this machine does not say whether it is installed.
async fn unkept(ctx: &Ctx) -> Option<Finding> {
    ctx.settings.data_root.as_ref()?;
    let held = ctx
        .seams
        .hosting
        .standing(Hostable::Watch.name())
        .await
        .ok()?;
    if settled(&held).installed() {
        return None;
    }
    let fillers = crate::seed::run::settled_fillers(ctx);
    let filled = |capability: &str| {
        fillers
            .as_ref()
            .and_then(|fillers| {
                fillers
                    .filling(capability)
                    .map(|(filler, _)| (fillers, filler))
            })
            .is_some_and(|(fillers, filler)| {
                filler.fronts.is_none() || fillers.fronted_by(filler).is_some()
            })
    };
    let mut said = vec!["If your data drive goes, nothing stops the stack".to_owned()];
    if filled(guard::CAPABILITY) {
        said.push(
            "If your VPN gets another port, downloads only hear of it at the next start or \
             check, and other people reach them less well until then"
                .to_owned(),
        );
    }
    if filled(fetch::CAPABILITY) {
        said.push("Subtitles of titles you delete stay behind".to_owned());
    }
    if crate::app::healing::healing(ctx).on {
        said.push("Stuck downloads are cleared only when you run lemonfiber queue heal".to_owned());
    }
    said.push(
        "This holds for as long as you do not run lemonfiber watch yourself. To have it kept \
         running for you: lemonfiber hosting install watch"
            .to_owned(),
    );
    Some(Finding::in_category(
        Category::Services,
        &format!("{HOSTED}.{}", Hostable::Watch.name()),
        UNKEPT,
        Verdict::Pass {
            note: Some(said.join(". ")),
        },
    ))
}

/// The finding about the stack's return, where the start at boot is installed.
async fn brought_back(ctx: &Ctx) -> Vec<Finding> {
    let Some(hosting) = installed(ctx, Hostable::Boot).await else {
        return unlooked(ctx).await.into_iter().collect();
    };
    let verdict = if matches!(hosting, Hosting::Orphaned) {
        Verdict::Warn(not_running(Hostable::Boot))
    } else {
        returned(ctx, hosting).await
    };
    vec![Finding::in_category(
        Category::Services,
        boot::CHECK,
        RETURNED,
        verdict,
    )]
}

/// That nothing of lemonfiber's looks after a restart, where the operator asked for the stack
/// to come back with this machine.
async fn unlooked(ctx: &Ctx) -> Option<Finding> {
    let reason = boot::unlooked(ctx).await?;
    Some(Finding::in_category(
        Category::Services,
        boot::CHECK,
        RETURNED,
        Verdict::Unverified {
            reason: reason.to_owned(),
            remedy: again(
                Hostable::Boot,
                "Have lemonfiber run once after each restart",
            ),
        },
    ))
}

/// What a bundled check about no one service reports against.
fn bundled(check: &str) -> Reported {
    Reported {
        check: check.to_owned(),
        service: None,
        origin: crate::origin::Origin::Bundled,
    }
}

/// How `what` stands with this machine, where it is installed.
async fn installed(ctx: &Ctx, what: Hostable) -> Option<Hosting> {
    let held = ctx.seams.hosting.standing(what.name()).await.ok()?;
    Some(settled(&held)).filter(|hosting| hosting.installed())
}

/// What `what`, installed and standing as `hosting`, comes to, where it wakes on a rhythm.
async fn finding(ctx: &Ctx, what: Hostable, hosting: Hosting) -> Option<Finding> {
    let judged = judged(ctx, what).await?;
    let ended = matches!(hosting, Hosting::Stopped | Hosting::Orphaned);
    let verdict = if ended && meant_to_end(ctx, what) {
        Verdict::Pass {
            note: Some("no period is arranged for requests, so the clock has ended".to_owned()),
        }
    } else if ended {
        Verdict::Warn(explained(ctx, not_running(what), &judged.wakes))
    } else {
        waking(ctx, what, &judged)
    };
    Some(Finding::in_category(
        Category::Services,
        &format!("{HOSTED}.{}", what.name()),
        TITLE,
        verdict,
    ))
}

/// What a running command's wakes come to.
fn waking(ctx: &Ctx, what: Hostable, judged: &Judged) -> Verdict {
    let since = since(&judged.wakes);
    match judged.wakes.state {
        WakesState::OnTime => Verdict::Pass {
            note: Some(format!("{} {since}", what.name())),
        },
        WakesState::Late => Verdict::Warn(explained(
            ctx,
            Problem::new(
                JOB_NOT_WAKING,
                format!("{} has stopped doing its work: it {since}", what.name()),
                costs(what),
                again(what, "Stop it and start it again"),
            ),
            &judged.wakes,
        )),
        WakesState::Unknown => Verdict::Unverified {
            reason: format!(
                "whether {} still does its work is not known: {}",
                what.name(),
                judged.unknown.as_deref().unwrap_or_default()
            ),
            remedy: again(what, "Stop it and start it again, then check again"),
        },
    }
}

/// What an installed command that is not running comes to.
fn not_running(what: Hostable) -> Problem {
    Problem::new(
        JOB_NOT_RUNNING,
        format!("{} is installed and is not running", what.name()),
        costs(what),
        again(what, "Start it again"),
    )
}

/// What nobody gets while `what` does not do its work.
fn costs(what: Hostable) -> String {
    format!(
        "This machine is asked to keep it running because it {}. That is not being done now.",
        what.guarantees()
    )
}

/// The remedy that installs `what` again, which starts it whatever it was doing.
fn again(what: Hostable, action: &str) -> Remedy {
    Remedy::new(action).with_detail(format!("lemonfiber hosting install {}", what.name()))
}

/// When a job last completed a wake, or since when it has not.
fn since(wakes: &HostedWakes) -> String {
    match (wakes.last_completed, wakes.started) {
        (Some(at), _) => format!("last did it at {}", at.said()),
        (None, Some(at)) => format!("has not done it since it started at {}", at.said()),
        (None, None) => "has not said that it did it".to_owned(),
    }
}

/// `problem`, with why the last wake came to nothing where that is kept, and which drive it was
/// where the one the data is on did not answer.
fn explained(ctx: &Ctx, problem: Problem, wakes: &HostedWakes) -> Problem {
    let Some(missed) = &wakes.missed else {
        return problem;
    };
    let root = ctx.settings.data_root.as_deref();
    let drive = root.filter(|_| missed.why == SILENT);
    problem.with_detail(match drive {
        Some(root) => format!("{} It is the one holding {}.", missed.why, root.display()),
        None => missed.why.clone(),
    })
}

/// What the stack's return after the last restart comes to.
async fn returned(ctx: &Ctx, hosting: Hosting) -> Verdict {
    if matches!(hosting, Hosting::Hosted) {
        return Verdict::Pass {
            note: Some("the stack is being brought back now".to_owned()),
        };
    }
    match boot::booted(ctx).await {
        Err(problem) => unknown(&problem.summary),
        Ok(report) if report.booted_at.is_none() => {
            unknown("this machine does not say when it last started")
        }
        Ok(report) => match failed(&report) {
            Some(why) if !up(ctx, &report).await => Verdict::Warn(
                Problem::declared(
                    BOOT_NOT_BACK,
                    "The stack did not come back after this machine last restarted",
                )
                .with_detail(why)
                .or_try(Remedy::new("Start it now").with_detail("lemonfiber up")),
            ),
            _ => Verdict::Pass {
                note: unsettled(&report),
            },
        },
    }
}

/// What the start after the last restart left unsettled, by the steps that did not come
/// through, where it left any.
fn unsettled(report: &BootReport) -> Option<String> {
    let left = &report.verified.as_ref()?.unsettled;
    let steps: Vec<&str> = left.iter().map(|one| one.step.as_str()).collect();
    (!steps.is_empty()).then(|| {
        format!(
            "the stack came back, and this did not follow its start: {}. lemonfiber boot says \
             why and what to do",
            steps.join(", ")
        )
    })
}

/// The verdict where what became of the last restart is not known.
fn unknown(why: &str) -> Verdict {
    Verdict::Unverified {
        reason: format!("whether the stack came back after the last restart is not known: {why}"),
        remedy: Remedy::new("See what is running").with_detail("lemonfiber ps"),
    }
}

/// Why the stack did not come back after the last restart, or nothing where it did or was
/// not to.
fn failed(report: &BootReport) -> Option<String> {
    match (&report.verified, &report.declined) {
        (Some(verified), _) => (verified.outcome != BootOutcome::Passed)
            .then(|| verified.said.clone().unwrap_or_default()),
        (None, Some(why)) => (why == boot::ENGINE_NEVER_CAME).then(|| why.clone()),
        (None, None) => Some("nothing tried to start it".to_owned()),
    }
}

/// Whether what had not come back then runs now: each service named then, or any at all
/// where none was.
async fn up(ctx: &Ctx, report: &BootReport) -> bool {
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return false;
    };
    let runs = |service: &str| {
        containers
            .iter()
            .any(|one| one.service == service && one.lifecycle == Lifecycle::Running)
    };
    match report.verified.as_ref().map(|verified| &verified.not_back) {
        Some(missing) if !missing.is_empty() => missing.iter().all(|service| runs(service)),
        _ => containers
            .iter()
            .any(|one| one.lifecycle == Lifecycle::Running),
    }
}

#[cfg(test)]
mod tests;
