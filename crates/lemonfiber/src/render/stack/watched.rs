//! How a finished guard of the data location is told, and the one a rehearsal would keep.

use lemonfiber_core::model::{SupervisionReport, Vigil};

use crate::render::Lines;

/// The lines a finished watch renders to.
///
/// For a person only. A machine-readable run renders the envelope the outcome
/// carries, the way every other answer does, so there is no second rendering here
/// that could describe the same ending differently.
pub(in crate::render) fn watch(report: &SupervisionReport) -> Lines {
    if let Some(would) = &report.would {
        return kept(would, &report.forms);
    }

    let mut lines = Lines::default();
    lines.put(format!("the watch ended: {}", report.reason));
    if report.stopped {
        lines.put(format!("stopped: {}", naming(&report.forms)));
    } else {
        lines.put(format!(
            "could not stop {} — check the services by hand",
            naming(&report.forms)
        ));
    }
    if !report.services.is_empty() {
        lines.put(format!("no longer running: {}", report.services.join(", ")));
    }
    for left in &report.unstopped {
        lines.put(format!("still running: {}: {}", left.service, left.because));
    }
    for one in &report.outside {
        lines.put(format!(
            "{} is not guarded and still writes where the drive was; {} stops it",
            one.service,
            one.command.join(" ")
        ));
    }
    if let Some(again) = &report.starts_again {
        lines.put(format!("once the drive is back, this starts it: {again}"));
    }
    if let Some(again) = &report.guards_again {
        lines.put(format!(
            "the guard ends here, and the next start you ask for starts it again; this does too: \
             {again}"
        ));
    }
    lines
}

/// The watch a rehearsal would keep, said the way a rehearsed lifecycle command says
/// what it would run: the argv first, because that is the sentence an operator is
/// checking, and the terms of the guard around it.
fn kept(would: &Vigil, forms: &[String]) -> Lines {
    let mut lines = Lines::default();
    lines.put("would run, the moment the data location went:");
    lines.put(format!("  {}", would.command.join(" ")));
    lines.spaced(format!(
        "watching {} every {}s, and stopping {}",
        would.root,
        would.every,
        naming(forms)
    ));
    lines.spaced("Nothing is being watched. Run it without --dry-run to keep the guard.");
    lines
}

/// The forms a watch stops, or what naming none of them means.
///
/// Said rather than left as an empty list, because a line ending in nothing reads as a
/// guard that would stop nothing at all — which is the opposite of what naming no form
/// asks for.
fn naming(forms: &[String]) -> String {
    if forms.is_empty() {
        return "the whole stack".to_owned();
    }
    forms.join(", ")
}
