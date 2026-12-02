//! A start the dashboard sent that offers to install a part this build carries: what it
//! came to is the question whether to install, under what is on offer, then the question
//! whether to give each approval those installs list, one at a time, and the last yes is
//! the same start answering that offer with every approval given.

use lemonfiber_core::app::{Command, InstallsAgreed};
use lemonfiber_core::model::LifecycleReport;

use super::offer::{Offer, Taken};
use super::reading::{lines_of, moved, Reading};
use super::{Press, Stage, Wanted};

/// Which question at an install is open: the install itself, or one approval its installs
/// list, and every approval still to be asked after it.
#[derive(Debug)]
pub(super) struct Asking {
    /// The approval asked about now, none while the install itself is.
    at: Option<String>,
    /// Every approval still to be asked, in the order the installs list them.
    left: std::collections::VecDeque<String>,
}

impl Asking {
    /// The question at the install itself, with every approval `report`'s installs list
    /// still to be asked.
    fn of(report: &LifecycleReport) -> Self {
        Self {
            at: None,
            left: report
                .installing
                .iter()
                .flat_map(|one| one.approvals.iter().cloned())
                .collect(),
        }
    }

    /// The approval asked about now, none while the install itself is.
    pub(super) fn at(&self) -> Option<&str> {
        self.at.as_deref()
    }
}

/// What a start came to: the question whether to install what it offers, where it
/// started nothing because nobody had answered that install, and otherwise what it did.
pub(super) fn started(offer: &'static Offer, mut taken: Taken, report: &LifecycleReport) -> Stage {
    let account = lines_of(&crate::render::stack::lifecycle(report));
    let unanswered =
        !report.rehearsed && report.command.is_empty() && !report.installing.is_empty();
    match (&mut taken.command, report.offer.as_ref()) {
        (
            Command::Up {
                offer: answering, ..
            }
            | Command::Switch {
                offer: answering, ..
            },
            Some(standing),
        ) if unanswered => {
            *answering = Some(InstallsAgreed::to(standing.clone()));
            Stage::Installing {
                offer,
                taken,
                account: Reading::of(account),
                asking: Asking::of(report),
            }
        }
        _ => Stage::Came(Reading::of(account)),
    }
}

/// At the question whether to install what a start offers, or to give one approval its
/// installs list: move through what is on offer, agree, or leave it. Only an explicit yes
/// to the install and to every approval after it installs and starts.
pub(super) fn installing(
    stage: &mut Stage,
    offer: &'static Offer,
    mut taken: Taken,
    mut account: Reading,
    mut asking: Asking,
    press: &Press,
) -> Wanted {
    if moved(&mut account, press) {
        *stage = Stage::Installing {
            offer,
            taken,
            account,
            asking,
        };
        return Wanted::Nothing;
    }
    if !matches!(*press, Press::Typed('y' | 'Y')) {
        return Wanted::Nothing;
    }
    if let Some(approval) = asking.at.take() {
        approve(&mut taken.command, approval);
    }
    if let Some(next) = asking.left.pop_front() {
        asking.at = Some(next);
        *stage = Stage::Installing {
            offer,
            taken,
            account,
            asking,
        };
        return Wanted::Nothing;
    }
    let command = taken.command.clone();
    *stage = Stage::Running { offer, taken };
    Wanted::Carry(command)
}

/// `command` answering its offer with `approval` given beside the approvals it already
/// gives.
fn approve(command: &mut Command, approval: String) {
    if let Command::Up {
        offer: Some(answering),
        ..
    }
    | Command::Switch {
        offer: Some(answering),
        ..
    } = command
    {
        answering.approved.push(approval);
    }
}

#[cfg(test)]
mod tests;
