//! What this machine keeps of lemonfiber's, on a terminal.
//!
//! The two directories lead, because the answer to "where is all this" is two paths
//! and an operator who reads no further has the whole of it. Each thing under them
//! is named with where it is and why it is kept, and the ones holding a credential
//! say so — that is the sentence that decides how carefully somebody treats a copy.
//!
//! What is *not* lemonfiber's comes last and is the part a removal turns on: an
//! operator about to remove everything needs to have read that the library is not
//! in the list before they agree to it, not afterwards.

use lemonfiber_core::platform::HOST_OS;
use lemonfiber_core::stored::{Job, Removal, Stored};

use super::Lines;

/// What is kept on this machine, and what became of it.
pub(crate) fn kept(report: &Stored) -> Lines {
    let mut lines = Lines::default();
    if let (Some(left), false) = (
        &report.only_backups,
        matches!(report.removal, Removal::Done { .. }),
    ) {
        lines.put(super::uninstall::only(left));
    }
    match &report.removal {
        Removal::Done { gone, left } => {
            let mut lines = removed(gone, left);
            lines.extend(jobs(report));
            lines.extend(elsewhere(report));
            return lines;
        }
        Removal::NotAsked => lines.put("What lemonfiber keeps on this machine:"),
        Removal::Unconfirmed => {
            lines.put("Removing everything lemonfiber keeps would take all of this:");
        }
    }
    for root in &report.roots {
        lines.spaced(format!("  {}", root.at));
        lines.put(format!("    {}", root.what));
    }
    for entry in &report.kept {
        lines.spaced(format!(
            "  {}{}",
            entry.what,
            if entry.secret {
                " — holds a credential"
            } else {
                ""
            }
        ));
        lines.put(format!("    at   {}", entry.at));
        lines.put(format!("    why  {}", entry.why));
    }
    lines.extend(theirs(report));
    lines.extend(jobs(report));
    lines.extend(untouched(report));
    lines.extend(elsewhere(report));
    if matches!(report.removal, Removal::Unconfirmed) {
        lines.spaced(report.backup.clone());
        lines.extend(running(report.running.as_deref()));
        lines.spaced(match &report.agreement {
            Some(agreement) => format!(
                "Nothing was removed. Start Docker and add --confirm to remove it. To remove it \
                 all the same, add --unseen {}: what goes is lost for good.",
                lemonfiber_platform::shell::typed(agreement, HOST_OS)
            ),
            None => "Nothing was removed. Add --confirm to remove it.".to_owned(),
        });
    }
    lines
}

/// Each service whose own files are among what is kept.
fn theirs(report: &Stored) -> Lines {
    let mut lines = Lines::default();
    if report.services.is_empty() {
        return lines;
    }
    lines.spaced(if matches!(report.removal, Removal::Unconfirmed) {
        "Each service's own files would go for good, its settings, accounts and history among \
         them:"
    } else {
        "Each service's own files, its settings, accounts and history among them:"
    });
    for one in &report.services {
        lines.put(format!("  {}", one.service));
        for at in &one.at {
            lines.put(format!("    at   {at}"));
        }
    }
    lines
}

/// Each job this machine keeps running for lemonfiber, and what a removal does with it.
fn jobs(report: &Stored) -> Lines {
    let mut lines = Lines::default();
    let Some(jobs) = &report.jobs else {
        lines.spaced(
            "The jobs this machine keeps running for lemonfiber could not be read. Nothing is \
             removed while they cannot be.",
        );
        return lines;
    };
    let (ours, others): (Vec<&Job>, Vec<&Job>) = jobs.iter().partition(|job| job.kept.is_none());
    if !ours.is_empty() {
        lines.spaced(match report.removal {
            Removal::Done { .. } => "Jobs taken off this machine:",
            Removal::Unconfirmed => "Jobs this machine keeps running, which would be taken off:",
            Removal::NotAsked => "Jobs this machine keeps running for lemonfiber:",
        });
        for job in ours {
            lines.put(format!("  {} — {}", job.name, job.what));
        }
    }
    if !others.is_empty() {
        lines.spaced("Jobs that are not this installation's, and stay:");
        for job in others {
            let why = job.kept.as_deref().unwrap_or_default();
            lines.put(format!("  {} — {why}", job.name));
        }
    }
    lines
}

/// What lemonfiber made at a media server it does not run, which a removal leaves there.
fn elsewhere(report: &Stored) -> Lines {
    let mut lines = Lines::default();
    let Some(left) = &report.elsewhere else {
        return lines;
    };
    if matches!(report.removal, Removal::Done { .. }) {
        lines.spaced("Still at your own media server, for you to remove there:");
        lines.put(format!("  {}", left.what));
        return lines;
    }
    lines.spaced("At your own media server, where no removal here reaches:");
    lines.put(format!("  {}", left.what));
    if matches!(report.removal, Removal::Unconfirmed) {
        lines.put(format!("    {}", left.why));
        lines.put(format!("    {}", left.by_hand));
    }
    lines
}

/// Which services stand in the way of a removal, or that nothing could say.
fn running(running: Option<&[String]>) -> Lines {
    let mut lines = Lines::default();
    match running {
        None => {
            lines.spaced(
                "Docker did not answer, so lemonfiber cannot tell whether a service still runs. \
                 One that does would go on writing to files that are being removed.",
            );
        }
        Some([]) => {}
        Some(names) => {
            lines.spaced(format!(
                "Still running: {}. Stop them first with lemonfiber down: nothing is removed \
                 while they run.",
                names.join(", ")
            ));
        }
    }
    lines
}

/// What is on this machine that lemonfiber does not keep and will not remove.
fn untouched(report: &Stored) -> Lines {
    let mut lines = Lines::default();
    if report.beside.is_empty() {
        return lines;
    }
    lines.spaced("Not lemonfiber's, and never removed:");
    for beside in &report.beside {
        lines.put(format!("  {} — {}", beside.what, beside.why));
    }
    lines
}

/// What a confirmed removal took, and what it could not.
fn removed(gone: &[String], left: &[lemonfiber_core::stored::Left]) -> Lines {
    let mut lines = Lines::default();
    if gone.is_empty() {
        lines.put("Nothing was removed.");
    } else {
        lines.put("Removed:");
        for at in gone {
            lines.put(format!("  {at}"));
        }
    }
    if left.is_empty() {
        lines.spaced("Your library, your downloads and the containers are untouched.");
        return lines;
    }
    lines.spaced("Still here, and each will have to be removed by hand:");
    for still in left {
        lines.put(format!("  {} — {}", still.at, still.why));
    }
    lines
}

#[cfg(test)]
mod tests;
