//! What a plugin's recordings say about the contracts its adapters speak, on a terminal.

use lemonfiber_core::plugin::{CaseVerdict, Conformed, Judged};

use super::super::Lines;
use super::counted;

/// Each case under the contract it is of, and what the whole comes to.
pub(crate) fn judged(read: &Conformed) -> Lines {
    let mut lines = Lines::default();
    lines.put(format!(
        "{} — what its recordings say about the contracts it speaks",
        read.id
    ));
    if !read.refusals.is_empty() {
        lines.spaced(format!(
            "Refused, {}:",
            counted(read.refusals.len(), "violation")
        ));
        for refusal in &read.refusals {
            lines.put(format!("  {} — {}", refusal.location, refusal.message));
        }
    }
    let mut contract = None;
    for one in &read.cases {
        if contract != Some(&one.contract) {
            lines.spaced(format!("  {}", one.contract));
            contract = Some(&one.contract);
        }
        lines.put(format!("    {:<26} {}", one.case, came_to(one)));
    }
    lines.spaced(if read.conforms && read.cases.is_empty() {
        "It speaks no contract, so there is nothing to judge."
    } else if read.conforms {
        "It conforms to every contract it speaks."
    } else {
        "It does not conform: a plugin whose recordings fail or cannot prove a case fills \
         none of that capability."
    });
    lines
}

/// What one case's recording came to, in a few words.
fn came_to(judged: &Judged) -> String {
    match (&judged.verdict, &judged.unshown) {
        (CaseVerdict::Passed, Some(why)) => format!("offered, and no recording shows it: {why}"),
        (CaseVerdict::Passed, None) => "the recording answers it".to_owned(),
        (CaseVerdict::Failed { faults }, _) => format!("refuted: {}", faults.join("; ")),
        (CaseVerdict::Unrecorded, _) => "unrecorded: no recording of it is there".to_owned(),
        (CaseVerdict::Unproven { why }, _) => format!("unproven: {why}"),
    }
}

#[cfg(test)]
mod tests;
