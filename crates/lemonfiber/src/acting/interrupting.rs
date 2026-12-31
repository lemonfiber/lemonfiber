//! What a stop, a restart or a switch the dashboard sends would interrupt, read once it is
//! known what it is taken on and named before the question.

use lemonfiber_core::app::{Command, Outcome};

use super::offer::{Offer, Taken};
use super::reading::{lines_of, moved, unexpected, Reading};
use super::{Press, Stage, Wanted};

/// Whether `command` stops something that may be downloading.
const fn stops(command: &Command) -> bool {
    matches!(
        command,
        Command::Down(_) | Command::Halt(_) | Command::Restart(_) | Command::Switch { .. }
    )
}

/// The question over `taken`, or the reading of what it would interrupt, which comes first
/// where it stops anything.
pub(super) fn asked(offer: &'static Offer, taken: Taken) -> Stage {
    if stops(&taken.command) {
        Stage::Interrupting {
            offer,
            taken,
            account: None,
        }
    } else {
        Stage::Confirming { offer, taken }
    }
}

/// What the loop has to go and read for `stage`: what is interrupted, where that is not read
/// yet.
pub(super) fn wanted(stage: &Stage) -> Wanted {
    match stage {
        Stage::Interrupting {
            taken,
            account: None,
            ..
        } => Wanted::Weigh(taken.command.clone()),
        _ => Wanted::Nothing,
    }
}

/// The question once what it interrupts is read: under each download and each client that did
/// not say, or on its own where there are none.
pub(super) fn read(offer: &'static Offer, taken: Taken, answer: &Outcome) -> Stage {
    match answer {
        Outcome::InFlight(report) if report.quiet() => Stage::Confirming { offer, taken },
        Outcome::InFlight(report) => {
            let covers = taken.covers.iter().filter(|_| taken.covers.len() > 1);
            let mut lines: Vec<String> = covers.map(|one| one.name.clone()).collect();
            lines.extend(lines_of(&crate::render::downloads::interrupting(report)));
            Stage::Interrupting {
                offer,
                taken,
                account: Some(Reading::of(lines)),
            }
        }
        _ => Stage::Came(Reading::of(unexpected())),
    }
}

/// While what it interrupts is read, back out or wait; once it is, move through it, agree with
/// an explicit yes, or leave it.
pub(super) fn interrupting(
    stage: &mut Stage,
    offer: &'static Offer,
    taken: Taken,
    account: Option<Reading>,
    press: &Press,
) -> Wanted {
    let Some(mut reading) = account else {
        if !matches!(*press, Press::Abandon) {
            *stage = Stage::Interrupting {
                offer,
                taken,
                account: None,
            };
        }
        return Wanted::Nothing;
    };
    if moved(&mut reading, press) {
        *stage = Stage::Interrupting {
            offer,
            taken,
            account: Some(reading),
        };
        return Wanted::Nothing;
    }
    super::offer::confirming(stage, offer, taken, press)
}
