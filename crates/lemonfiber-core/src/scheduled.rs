//! Run-and-exit services: which are installed, when each falls due, and what its runs
//! left behind.

pub(crate) mod fires;
pub mod kept;

use lemonfiber_manifest::schedule::{Cron, Schedule};
use lemonfiber_manifest::Manifest;

use crate::app::outcome::unquoted;
use crate::app::Ctx;

use crate::condition::Fault;
use crate::error::codes::host::SCHEDULED_RUN_FAILED;
use crate::error::{Problem, Remedy};
use crate::plugin::Installed;

use kept::ScheduledRun;

/// The check a run-and-exit service's last run is filed under, before the service's id.
pub const CHECK: &str = "services.scheduled.";

/// One run-and-exit service, the stack's own or an installed plugin's, and the schedule it
/// declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Scheduled {
    /// Its id, which is its Compose service name.
    pub(crate) service: String,
    /// What the operator knows it as.
    pub(crate) name: String,
    /// The Compose profile it sits in, which says the forms it runs with.
    pub(crate) profile: String,
    /// The setting naming its times, and the times where the setting holds none.
    pub(crate) schedule: Schedule,
}

impl Scheduled {
    /// The times it runs at: what the setting holds, or the declared default where it
    /// holds nothing, or nothing where that names no time.
    pub(crate) fn times(&self, held: &dyn Fn(&str) -> Option<String>) -> Option<Cron> {
        let value = held(&self.schedule.setting).filter(|value| !value.trim().is_empty());
        Cron::parse(value.as_deref().unwrap_or(&self.schedule.default))
    }

    /// The check its last run is filed under.
    pub(crate) fn check(&self) -> String {
        checked(&self.service)
    }
}

/// What the name of each run-and-exit service's job begins with.
const RUN: &str = "run-";

/// The name this machine's scheduler holds `service`'s job under.
pub(crate) fn job(service: &str) -> String {
    format!("{RUN}{service}")
}

/// The service whose job is called `job`, where it is one's.
pub(crate) fn service_of(job: &str) -> Option<&str> {
    job.strip_prefix(RUN).filter(|service| !service.is_empty())
}

/// What `service`'s job does, in one sentence.
pub(crate) fn guarantees(service: &str) -> String {
    format!("runs {service} at the times its schedule names")
}

/// Whether `held` is a job this machine's scheduler fires.
pub(crate) fn fires(held: &crate::ports::hosting::Held) -> bool {
    held.standing == crate::ports::hosting::Standing::Running && !held.orphaned()
}

/// The check the last run of `service` is filed under.
pub(crate) fn checked(service: &str) -> String {
    format!("{CHECK}{service}")
}

/// Every run-and-exit service: each the project writes of the stack's own in `stack`, in
/// the order it declares them, then each of `installed` in the order the register lists
/// them.
pub(crate) fn all(stack: Option<&Manifest>, installed: &[Installed]) -> Vec<Scheduled> {
    let own = stack
        .into_iter()
        .flat_map(|manifest| crate::project::written(manifest, installed))
        .filter_map(|service| {
            service.schedule.as_ref().map(|schedule| Scheduled {
                service: service.id.clone(),
                name: service.name.clone(),
                profile: service.profile.clone(),
                schedule: schedule.clone(),
            })
        });
    let theirs = installed.iter().flat_map(|one| {
        let profile = crate::plugin::profile_of(one);
        one.services.iter().filter_map(move |placed| {
            placed.fields.schedule.as_ref().map(|schedule| Scheduled {
                service: placed.service.clone(),
                name: placed.called().to_owned(),
                profile: profile.clone(),
                schedule: schedule.clone(),
            })
        })
    });
    own.chain(theirs).collect()
}

/// Every run-and-exit service of the stack `ctx` reads and of `installed`.
pub(crate) fn of(ctx: &Ctx, installed: &[Installed]) -> Vec<Scheduled> {
    all(
        ctx.stack.checked_manifest(ctx.today()).ok().as_ref(),
        installed,
    )
}

/// Every run-and-exit service of `was` that `would` no longer runs on a schedule.
pub(crate) fn dropped(was: &Installed, would: &Installed) -> Vec<String> {
    let staying = all(None, std::slice::from_ref(would));
    all(None, std::slice::from_ref(was))
        .into_iter()
        .map(|one| one.service)
        .filter(|service| !staying.iter().any(|one| one.service == *service))
        .collect()
}

/// The run-and-exit service of `scheduled` that `service` names, where it names one.
pub(crate) fn named(scheduled: Vec<Scheduled>, service: &str) -> Option<Scheduled> {
    scheduled.into_iter().find(|one| one.service == service)
}

/// The service whose schedule reads `setting`, where one does.
pub(crate) fn reading<'a>(scheduled: &'a [Scheduled], setting: &str) -> Option<&'a Scheduled> {
    scheduled.iter().find(|one| one.schedule.setting == setting)
}

/// What `service`'s last run comes to where it did not exit zero, or nothing where it
/// did.
pub(crate) fn failed(service: &str, ran: &ScheduledRun) -> Option<Problem> {
    if ran.succeeded() {
        return None;
    }
    let summary = ran.exit.map_or_else(
        || format!("The last scheduled run of {service} ended before it exited"),
        |exit| format!("The last scheduled run of {service} exited with {exit}"),
    );
    let problem = Problem::new(
        SCHEDULED_RUN_FAILED,
        summary,
        format!(
            "What {service} runs to do was not done this time. It runs again at its next time."
        ),
        Remedy::new("Deal with what its last lines say, then run it again")
            .with_detail(format!("lemonfiber restart {service}")),
    );
    Some(if ran.log.is_empty() {
        problem
    } else {
        problem.with_detail(ran.log.join("\n"))
    })
}

/// What a schedule setting naming no time comes to.
pub(crate) fn timeless(scheduled: &Scheduled) -> Problem {
    let service = &scheduled.service;
    let setting = &scheduled.schedule.setting;
    Problem::new(
        SCHEDULED_RUN_FAILED,
        format!("{service} is not running at any time: {setting} names none"),
        format!("What {service} runs to do is not being done."),
        Remedy::new(
            "Set it to a five-field cron expression or one of @hourly, @daily, @weekly and \
             @monthly",
        )
        .with_detail(format!("lemonfiber settings set {setting}=@daily")),
    )
}

/// The condition `problem` raises, carrying `exit`.
pub(crate) fn fault(problem: &Problem, exit: Option<i32>) -> Fault {
    Fault::of(problem).exited(exit)
}

/// `$outcome` as whoever is not the operator is handed it: each answer `cut` names through what
/// takes a service's lines out of it, and each `whole` names as it is, since none of them holds
/// one or it is given only where the logs are read. `whole` says nothing about secrets: an answer
/// under it may hold a link, a token or a key of its own, which only who may ask for it is given.
/// An answer neither names does not compile.
macro_rules! handed {
    ($outcome:expr, cut { $($cut:ident => $by:path,)* } whole { $($whole:ident)* }) => {
        match $outcome {
            $(crate::app::Outcome::$cut(report) => crate::app::Outcome::$cut($by(report)),)*
            whole @ ($(crate::app::Outcome::$whole(_))|*) => whole,
        }
    };
}

impl crate::app::Outcome {
    /// The outcome as a key that is no member's is answered with it: every run it carries,
    /// and every doctor finding on one, without the lines the run wrote, which only the
    /// operator is handed; every other answer without any line of a service it quotes; a
    /// running copy without what only the operator's reads name; every mark on a service
    /// without the proofs it names or why it could not be stopped; the reset of an administrator
    /// without the password it set.
    #[must_use]
    pub fn for_a_key(self) -> Self {
        handed! {
            self,
            cut {
                Status => unquoted::status,
                Plugins => unquoted::plugins,
                PluginRecording => unquoted::recording,
                Substitution => unquoted::substitution,
                Settings => unquoted::settings,
                Reset => unquoted::reset,
                Restore => unquoted::restore,
                Config => unquoted::config,
                Credentials => unquoted::credentials,
                Undo => unquoted::undo,
                Ran => crate::model::RunReport::unlogged,
                Boot => unquoted::boot,
                Lifecycle => unquoted::lifecycle,
                Update => unquoted::update,
                Copying => crate::copying::Copying::for_a_key,
                Doctor => unquoted::doctor,
                Seed => unquoted::seed,
                Walkthrough => unquoted::walkthrough,
                AdministratorReset => unquoted::administrator_reset,
            }
            whole {
                Version Forms Preview Quality Subtitles CrossSeed Announce PlaybackStats Cleanup
                Metrics MetricsDashboard ViewingHistory SubtitleLanguages Alerts History Migration
                Adoption Beside Replacement Import Upgrade Music Trace Household Held Playing Title
                PartWay Granted Watched Channels Guide Tuned Play SubtitleFlagged Approved Renewed
                Askable AskableKinds Asked Hosting FrontDoor Stack Settled News Stuck Automations
                Watcher Queue Word Glossary Clients Invitation Handoff Pairing Certificate Minted
                KeyClaim Keys DeviceKey DeviceKeys DeviceKeyMetadata PushEndpoint PushEndpoints
                PushKey Wake Notify NotifyMine Removal Catalogue Wiring Outbound Password
                PluginCatalogue PluginClaims PluginConformance PluginProvenance Provenance Stored
                SelfUpdate Space StopSeeding Bandwidth Pausing Repair Uninstall Wizard Backup Bundle
                Archives HouseholdChoice Watch Upkeep WalkthroughOffer Surfaced Admitting Logs InFlight
                Served
            }
        }
    }
}

/// Take out of `finding` what its service said for itself and each line of a service its problem
/// quotes, and the lines a run-and-exit service's last run wrote, where it is one of theirs.
pub(crate) fn unlogged_finding(finding: &mut crate::doctor::Finding) {
    finding.said = None;
    unlogged_verdict(&finding.check, &mut finding.verdict);
}

/// Take each line of a service out of `verdict`, what `check` came to.
pub(crate) fn unlogged_verdict(check: &str, verdict: &mut crate::doctor::Verdict) {
    if let crate::doctor::Verdict::Warn(problem) | crate::doctor::Verdict::Fail(problem) = verdict {
        *problem = problem.for_a_key();
        if check.starts_with(CHECK) {
            problem.detail = None;
        }
    }
}

/// Each of `services` without the lines its last run wrote.
#[must_use]
pub fn unlogged(
    services: Vec<crate::model::ScheduledService>,
) -> Vec<crate::model::ScheduledService> {
    services
        .into_iter()
        .map(crate::model::ScheduledService::unlogged)
        .collect()
}

#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
mod tests;
