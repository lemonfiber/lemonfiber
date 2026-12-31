//! What setup asks this machine to keep running: the start that brings the stack back after a
//! restart, and the guard that keeps watch. A yes installs one as `lemonfiber hosting install`
//! does, and a no takes off the one that stands.

use crate::app::command::{Hostable, Keeping};
use crate::app::hosting::{self, jobs};
use crate::app::Ctx;
use crate::autostart::DECLINE_CONSEQUENCE;
use crate::error::Problem;
use crate::model::{BackgroundJob, Consequences, Hosting};
use crate::wizard::{Answers, Step};

/// What does not happen while nothing keeps watch, said beside the question and after a no.
pub const UNWATCHED: &str =
    "If your data drive goes away, nothing stops the services. A new port from your VPN is only \
     passed on at a start, with the doctor or while the dashboard is open. The subtitles of \
     titles you delete stay behind.";

/// What a yes to keeping watch leaves open, said beside the question.
pub const FIRST_MINUTES: &str =
    "After a restart Docker starts first, so if your data drive is missing, something can still \
     be written in the first minutes.";

/// What is said beside the question of the step `at`, where that asks about one of these.
pub(super) fn consequences(at: Step) -> Option<Consequences> {
    let (no, yes) = match at {
        Step::Autostart => (DECLINE_CONSEQUENCE, None),
        Step::Watch => (UNWATCHED, Some(FIRST_MINUTES)),
        _ => return None,
    };
    Some(Consequences {
        no: no.to_owned(),
        yes: yes.map(str::to_owned),
    })
}

/// Each job setup asks about, in the order it asks.
const ASKED: [Hostable; 2] = [Hostable::Boot, Hostable::Watch];

/// Install each job `answers` says yes to and take off each it says no to, and how each then
/// stands. On a rehearsal, how each stands, with the answer it was given.
///
/// A job that could not be installed or taken off is said with why, and stops nothing.
pub(super) async fn settled(ctx: &Ctx, answers: &Answers) -> Vec<BackgroundJob> {
    let mut jobs = Vec::with_capacity(ASKED.len());
    for what in ASKED {
        let wanted = asked(answers, what);
        let why = if ctx.dry_run {
            None
        } else if wanted {
            installed(ctx, what).await
        } else {
            taken_off(ctx, what).await
        };
        jobs.push(standing(ctx, what, wanted, why).await);
    }
    jobs
}

/// Whether `answers` asks for `what`.
fn asked(answers: &Answers, what: Hostable) -> bool {
    let answer = match what {
        Hostable::Boot => answers.autostart,
        _ => answers.watch,
    };
    answer.unwrap_or(false)
}

/// Install `what`, and why it could not be, where it could not. One another installation put
/// there is left as it is. This restart counts as dealt with before the start at boot is
/// placed, which runs at once and then starts nothing.
async fn installed(ctx: &Ctx, what: Hostable) -> Option<String> {
    match standing_job(ctx, what).await {
        Err(why) => return Some(why),
        Ok(Some(job)) if !job.ours() => return job.elsewhere,
        Ok(_) => {}
    }
    if what == Hostable::Boot {
        crate::app::boot::dealt_with(ctx).await;
    }
    let installing = Keeping::Install {
        what,
        forms: Vec::new(),
    };
    let refused = hosting::hosting(ctx, installing).await.err()?;
    Some(because(&refused))
}

/// Take `what` off where this installation put it there, and why it stayed, where it did.
async fn taken_off(ctx: &Ctx, what: Hostable) -> Option<String> {
    let job = match standing_job(ctx, what).await {
        Ok(job) => job?,
        Err(why) => return Some(why),
    };
    if !job.ours() {
        return job.elsewhere;
    }
    let refused = hosting::hosting(ctx, Keeping::Remove { what })
        .await
        .err()?;
    Some(because(&refused))
}

/// The job that stands under the name of `what`, whichever installation put it there; none
/// where this machine has no service manager to hold one.
///
/// # Errors
///
/// Why this machine does not say which jobs stand.
async fn standing_job(ctx: &Ctx, what: Hostable) -> Result<Option<jobs::Job>, String> {
    if !ctx.seams.hosting.manager().configurable() {
        return Ok(None);
    }
    let jobs = jobs::standing(ctx).await?;
    Ok(jobs.into_iter().find(|job| job.name == what.name()))
}

/// A refusal in one line: what happened, and the machine's own words where it gave any.
fn because(refused: &Problem) -> String {
    refused.detail.as_ref().map_or_else(
        || refused.summary.clone(),
        |detail| format!("{}: {detail}", refused.summary),
    )
}

/// How `what` stands, asked for or not.
async fn standing(ctx: &Ctx, what: Hostable, wanted: bool, why: Option<String>) -> BackgroundJob {
    let standing = ctx
        .seams
        .hosting
        .standing(what.name())
        .await
        .map_or(Hosting::Unsupported, |held| hosting::settled(&held));
    BackgroundJob {
        name: what.name().to_owned(),
        wanted,
        standing,
        why,
        lacking: (!standing.installed()).then(|| lacking(what).to_owned()),
        command: format!("lemonfiber hosting install {}", what.name()),
    }
}

/// What does not happen while `what` is not installed.
const fn lacking(what: Hostable) -> &'static str {
    match what {
        Hostable::Boot => DECLINE_CONSEQUENCE,
        _ => UNWATCHED,
    }
}

#[cfg(test)]
mod tests;
