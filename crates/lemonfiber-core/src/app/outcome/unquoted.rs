//! What an act came to, as anybody but the operator is handed it: without the lines a service
//! wrote.
//!
//! Every answer that can quote a service is here whether or not a key may ask for it today, so
//! what a key is entitled to can grow without an answer telling it a service's lines.

use crate::app::putting_back::Reversal;
use crate::credential::{Inventory, Propagation, Reach, Settled};
use crate::error::Reason;
use crate::model::{
    BootReport, ConfigReport, FirstStart, LifecycleReport, ResetReport, SettingsReport,
    SubstitutionReport, Unchecked, Unran, Unsettled,
};
use crate::plugin::{Install, Installed, Installs, Proving};
use crate::update::run::{Moved, Report};

/// `report` without the last lines of each service that did not stay up, nor any line it
/// quotes.
pub(crate) fn lifecycle(mut report: LifecycleReport) -> LifecycleReport {
    for down in &mut report.down {
        down.said.clear();
    }
    first(&mut report.first);
    after(&mut report.unsettled, &mut report.guards);
    report
}

/// `report` without any line of a service it quotes.
pub(crate) fn update(mut report: Report) -> Report {
    first(&mut report.first);
    after(&mut report.unsettled, &mut report.guards);
    after(&mut [], &mut report.moved);
    down(&mut report.stayed_down);
    report
}

/// `report` without any line of a service what its verifications left quotes.
pub(crate) fn boot(mut report: BootReport) -> BootReport {
    let kept = [&mut report.verified, &mut report.last_verified];
    for verification in kept.into_iter().flatten() {
        after(&mut verification.unsettled, &mut []);
    }
    report
}

/// `report` without any line of a service it quotes.
pub(crate) fn substitution(mut report: SubstitutionReport) -> SubstitutionReport {
    down(&mut report.unran);
    after(&mut report.unsettled, &mut report.guards);
    report
}

/// `report` without any line of a service it quotes.
pub(crate) fn settings(mut report: SettingsReport) -> SettingsReport {
    after(&mut report.unsettled, &mut report.guards);
    if let Some(change) = &mut report.change {
        each(change.unrestarted.as_mut());
        unchecked(&mut change.unchecked);
        proofs(&mut change.proved);
    }
    if let Some(entered) = &mut report.entered {
        each(entered.unrestarted.as_mut());
        unchecked(&mut entered.unchecked);
        proofs(&mut entered.proved);
    }
    report
}

/// `report` without any line of a service it quotes.
pub(crate) fn reset(mut report: ResetReport) -> ResetReport {
    after(&mut report.unsettled, &mut report.guards);
    report
}

/// `report` without any line of a service it quotes.
pub(crate) fn config(mut report: ConfigReport) -> ConfigReport {
    let refusal = report.review.as_mut().and_then(|one| one.refusal.as_mut());
    each(refusal);
    reached(&mut report.consumers);
    report
}

/// `inventory` without any line of a service it quotes.
pub(crate) fn credentials(mut inventory: Inventory) -> Inventory {
    let revoked = inventory.revoked.as_mut().map(|one| &mut one.unrestarted);
    let granted = inventory.granted.as_mut().map(|one| &mut one.unrestarted);
    each(revoked.into_iter().chain(granted).flatten());
    if let Some(rotated) = &mut inventory.rotated {
        if let Settled::Refused { detail } = &mut rotated.settled {
            cut(detail);
        }
        reached(&mut rotated.consumers);
    }
    inventory
}

/// `reversal` without any line of a service it quotes.
pub(crate) fn undo(mut reversal: Reversal) -> Reversal {
    noted(&mut reversal);
    reversal
}

/// `installs` without any line of a service it quotes, each mark without the proofs it names
/// or why its service could not be stopped.
pub(crate) fn plugins(mut installs: Installs) -> Installs {
    installs.installed = installs
        .installed
        .into_iter()
        .map(Installed::undetailed)
        .collect();
    after(&mut installs.unsettled, &mut installs.guards);
    if let Some(one) = installs.install.as_deref_mut() {
        install(one);
    }
    if let Some(update) = installs.update.as_deref_mut() {
        noted(&mut update.went_back);
        install(&mut update.install);
    }
    if let Some(removal) = &mut installs.removal {
        noted(&mut removal.went_back);
    }
    if let Some(proof) = &mut installs.proof {
        proofs(&mut proof.proofs);
    }
    installs
}

/// `install` without any line of a service it quotes.
fn install(install: &mut Install) {
    proofs(&mut install.proofs);
    if let Some(reversed) = &mut install.reversed {
        noted(reversed);
    }
}

/// `first` without any line of a service it quotes.
fn first(first: &mut FirstStart) {
    each(first.unclaimed.iter_mut().map(|one| &mut one.why));
    unchecked(&mut first.unchecked);
    proofs(&mut first.proved);
}

/// Each part whose owner could not be checked, without any line of a service it quotes.
fn unchecked(unchecked: &mut [Unchecked]) {
    each(unchecked.iter_mut().map(|one| &mut one.why));
}

/// Each proof without what the service it asks wrote.
fn proofs(proofs: &mut [Proving]) {
    for proof in proofs {
        proof.said.clear();
    }
}

/// Each step left after an act and each move with what it left, without any line of a service
/// it quotes.
fn after(unsettled: &mut [Unsettled], moved: &mut [Moved]) {
    each(unsettled.iter_mut().map(|one| &mut one.why));
    for one in moved {
        each(one.unsettled.iter_mut().map(|left| &mut left.why));
        each(one.why.as_mut());
    }
}

/// Each service that did not come up, without any line of it.
fn down(unran: &mut [Unran]) {
    each(unran.iter_mut().map(|one| &mut one.because));
}

/// Each consumer a credential did not reach, without any line of a service it quotes.
fn reached(consumers: &mut [Propagation]) {
    for one in consumers {
        if let Reach::Failed { detail } = &mut one.reach {
            cut(detail);
        }
    }
}

/// What `reversal` notes, without any line of a service it quotes.
fn noted(reversal: &mut Reversal) {
    each(reversal.noted.iter_mut().map(|one| &mut one.because));
}

/// Each of `reasons` without the lines it quotes.
fn each<'a>(reasons: impl IntoIterator<Item = &'a mut Reason>) {
    for reason in reasons {
        cut(reason);
    }
}

/// `reason` without the lines it quotes.
fn cut(reason: &mut Reason) {
    *reason = std::mem::replace(reason, Reason::all([])).without_lines();
}

#[cfg(test)]
mod tests;
