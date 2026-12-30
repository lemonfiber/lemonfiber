//! The one gate every action the engine is composed for passes, whoever chose it: each
//! service it names to run, refused where the stack holds it back, for whichever reason.

use super::registry::GivenUp;
use crate::error::codes::stack::{
    SERVICE_OWED, SERVICE_SHUT, SERVICE_UNEGRESSED, SERVICE_UNFENCED, SERVICE_WAITING,
};
use crate::error::{Problem, Remedy};
use crate::model::Waiting;
use crate::project::Project;
use crate::stack::compose::Action;

/// Why the stack holds a service back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hold<'a> {
    /// Whoever left the household is not kept out yet of the accounts a restore brought back,
    /// which it holds or leads to.
    Shut,
    /// A proof its plugin owes was asked of it and did not hold, or it runs with one that
    /// owes one.
    Owed,
    /// It waits for what only the operator gives, or runs through or beside one that does.
    Waiting,
    /// No fence can be written for it, and why.
    Unfenced(&'a crate::fence::Unfenced),
    /// No egress can be written for it, and why.
    Unegressed(&'a crate::egress::Unegressed),
}

impl<'a> Hold<'a> {
    /// Every reason `project` holds `service` back, in the order a start naming it is
    /// refused for them.
    pub(crate) fn of(project: &'a Project, service: &str) -> Vec<Self> {
        let shut = project.shut.iter().any(|one| one == service);
        let owed = project.owing.iter().any(|one| one == service);
        let among = |held: &[String]| held.iter().any(|one| one == service);
        let waiting = among(&project.wanting) || !(shut || owed) && among(&project.waiting);
        let unfenced = project
            .unfenced
            .iter()
            .find(|(one, _)| one == service)
            .map(|(_, why)| Self::Unfenced(why));
        let unegressed = project
            .unegressed
            .iter()
            .find(|(one, _)| one == service)
            .map(|(_, why)| Self::Unegressed(why));
        [
            shut.then_some(Self::Shut),
            owed.then_some(Self::Owed),
            waiting.then_some(Self::Waiting),
        ]
        .into_iter()
        .chain([unfenced, unegressed])
        .flatten()
        .collect()
    }

    /// Why `project` holds `service` back, in the words a start naming it is refused with,
    /// `wanting` saying what each service held back waits for; nothing where it does not.
    pub(super) fn said(
        project: &'a Project,
        service: &str,
        wanting: impl Fn() -> Vec<Waiting>,
    ) -> Option<String> {
        let why: Vec<String> = Self::of(project, service)
            .into_iter()
            .map(|hold| hold.refusal(service, &wanting))
            .map(|refused| refused.detail.unwrap_or(refused.summary))
            .collect();
        (!why.is_empty()).then(|| why.join("; "))
    }

    /// Whether it is for want of what the engine answers a run of the fence's image.
    const fn unanswered(self) -> bool {
        match self {
            Self::Shut | Self::Owed | Self::Waiting => false,
            Self::Unfenced(why) => why.unanswered(),
            Self::Unegressed(why) => why.unanswered(),
        }
    }

    /// The refusal of an action naming `service` held back for this reason, `wanting`
    /// saying what each service held back waits for.
    fn refusal(self, service: &str, wanting: impl FnOnce() -> Vec<Waiting>) -> Box<Problem> {
        match self {
            Self::Shut => shut(service, wanting),
            Self::Owed => owed(service),
            Self::Waiting => waiting(service, wanting),
            Self::Unfenced(why) => super::fenced::refused(service, *why),
            Self::Unegressed(why) => super::egressed::refused(service, *why),
        }
    }
}

/// Who chose an action, which settles which hold it may pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Chooser {
    /// Whoever names the services: every hold refuses it.
    Naming,
    /// lemonfiber, for a start it chose itself: it leaves out what is held first, and every
    /// hold refuses what is left.
    Leaving,
    /// The act that gives or changes what a service owed a proof reads, which starts it to
    /// ask that proof: it passes [`Hold::Owed`], and every other hold refuses it.
    Proving,
    /// The act that keeps whoever left the household out of the accounts a restore brought
    /// back, which starts what holds them where only this machine reaches it: it passes
    /// [`Hold::Shut`] and [`Hold::Owed`], and every other hold refuses it.
    KeepingOut,
}

impl Chooser {
    /// [`Self::Leaving`] where lemonfiber chose a start that leaves what is held out,
    /// [`Self::Naming`] otherwise.
    pub(crate) const fn of(leaving_held: bool) -> Self {
        if leaving_held {
            Self::Leaving
        } else {
            Self::Naming
        }
    }

    /// Whether an action it chose may run a service held back for `hold`.
    const fn passes(self, hold: Hold<'_>) -> bool {
        matches!(
            (self, hold),
            (Self::Proving | Self::KeepingOut, Hold::Owed) | (Self::KeepingOut, Hold::Shut)
        )
    }
}

/// Each service `action` runs by name: those a start or a restart names, and the one a
/// one-off run runs; none for any other action.
fn named(action: &Action) -> &[String] {
    match action {
        Action::Start(services) | Action::Restart(services) => services,
        Action::Once(service) => std::slice::from_ref(service),
        _ => &[],
    }
}

/// Nothing where `action`, as `chooser` chose it, runs by name no service `project` holds
/// back for a reason `chooser` may not pass.
///
/// # Errors
///
/// The refusal for the first reason of the first service it names that is held back, naming each
/// other one beside it, `wanting` saying what each service held back waits for, with the rate limit
/// an image of `given_up` was refused for beneath it where the engine was not asked over that.
pub(super) fn gated(
    action: &Action,
    project: &Project,
    chooser: Chooser,
    given_up: &GivenUp,
    wanting: impl Fn() -> Vec<Waiting>,
) -> Result<(), Box<Problem>> {
    for service in named(action) {
        let mut holds = Hold::of(project, service);
        holds.retain(|hold| !chooser.passes(*hold));
        if let Some((hold, others)) = holds.split_first() {
            let mut refused = hold.refusal(service, &wanting);
            let others = others.iter().map(|hold| hold.refusal(service, &wanting));
            let others = others.map(|other| other.detail.unwrap_or(other.summary));
            let said: Vec<String> = refused.detail.take().into_iter().chain(others).collect();
            refused.detail = (!said.is_empty()).then(|| said.join("; "));
            return Err(if hold.unanswered() {
                Box::new(given_up.beneath(*refused))
            } else {
                refused
            });
        }
    }
    Ok(())
}

/// Whether `refused` is the gate's refusal of a service the project holds back, rather than
/// one saying the project could not be read.
pub(crate) fn holds(refused: &Problem) -> bool {
    [
        SERVICE_SHUT,
        SERVICE_OWED,
        SERVICE_WAITING,
        SERVICE_UNFENCED,
        SERVICE_UNEGRESSED,
    ]
    .contains(&refused.code)
}

/// The refusal of an action naming `service`, held back until whoever left the household is
/// kept out of the accounts a restore brought back, naming who could not be as `wanting` says.
fn shut(service: &str, wanting: impl FnOnce() -> Vec<Waiting>) -> Box<Problem> {
    let held = wanting();
    let said = held.iter().find(|one| one.service == service);
    let problem = Problem::new(
        SERVICE_SHUT,
        format!(
            "{service} stays stopped until whoever left the household is kept out of the restored \
             accounts, so it was not started"
        ),
        "A restore brought the accounts back as they were when the backup was made, and whoever \
         left since could still sign in.",
        Remedy::new(
            "Run lemonfiber up, which first tries again to keep them out, or restore another \
             backup",
        ),
    );
    Box::new(match said {
        Some(one) => problem.with_detail(one.said()),
        None => problem,
    })
}

/// The refusal of an action naming `service`, held back until every proof owed it holds.
fn owed(service: &str) -> Box<Problem> {
    Box::new(Problem::new(
        SERVICE_OWED,
        format!("{service} is held back until every proof owed it holds, so it was not started"),
        "A proof its plugin owes was asked of it and did not hold.",
        Remedy::new(
            "Run lemonfiber plugin prove with the name of its plugin, which lemonfiber status \
             gives: that starts it and asks every proof owed it again. So does giving it what it \
             waits for with lemonfiber settings secret, or changing what it reads with lemonfiber \
             settings set",
        ),
    ))
}

/// The refusal of an action naming `service`, held back until the operator gives what it
/// needs, naming everything it waits for as `wanting` says, never by value.
fn waiting(service: &str, wanting: impl FnOnce() -> Vec<Waiting>) -> Box<Problem> {
    let said = wanting()
        .iter()
        .find(|one| one.service == service)
        .map_or_else(
            || format!("{service} waits for what only the operator gives"),
            Waiting::said,
        );
    Box::new(
        Problem::new(
            SERVICE_WAITING,
            format!(
                "{service} is held back until the operator gives what it needs, so it was not \
                 started"
            ),
            "It waits for a setting or a secret only the operator gives, or runs through or \
             beside a service that does.",
            Remedy::new(
                "Give it what it waits for with lemonfiber settings set or lemonfiber settings \
                 secret: that starts it where a form holding it runs",
            ),
        )
        .with_detail(said),
    )
}

#[cfg(test)]
mod tests;
