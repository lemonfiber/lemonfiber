//! What the operator has configured, where each setting came from, and what a change to
//! one would do.

use lemonfiber_core::model::{ConfigReport, SettingReport};
use lemonfiber_core::origin::Origin;
use lemonfiber_core::reconfigure::{Review, Stance};

use super::{reconfigure, Lines};

/// What the operator has configured, and what a change to it would do.
pub(super) fn settings(report: &ConfigReport) -> Lines {
    let mut lines = Lines::default();
    for setting in &report.settings {
        lines.put(format!(
            "{}={}  — {}",
            setting.key,
            setting.value,
            came_from(&setting.origin)
        ));
    }
    if let Some(review) = &report.review {
        let change = &review.change;
        lines.put(format!(
            "{}: {} → {}",
            change.key,
            change.from.as_deref().unwrap_or(UNSET),
            change.to
        ));
        for line in verdict(review, report.rehearsed) {
            lines.put(line);
        }
        // What the change comes to on this machine, under the verdict rather than
        // over it: the operator reads whether it landed first and why second.
        lines.extend(reconfigure::found(&review.findings));
    }
    if !report.consumers.is_empty() {
        lines.spaced("Everything that authenticates with it:");
        for one in &report.consumers {
            lines.put(format!(
                "  {} — {}",
                one.consumer,
                super::credentials::reached(&one.reach)
            ));
        }
    }
    // Said at the moment the choice is being made, and only then — the checks
    // deliberately do not raise it again on every run afterwards.
    if let Some(consequence) = &report.consequence {
        lines.put(String::new());
        lines.put(consequence.clone());
    }
    // Last, so the values and any change to one read as one block. These are the
    // footnotes to the listing above rather than part of it, and a sentence sitting
    // between a setting and the change being made to it would read as being about the change.
    lines.extend(unsettled(&report.settings));
    lines
}

/// How one setting's origin reads on the line beside it.
fn came_from(origin: &Origin) -> String {
    match origin {
        Origin::Bundled => "lemonfiber's own".to_owned(),
        Origin::Operator => "yours".to_owned(),
        Origin::Plugin { named } => format!("set by plugin {named}"),
        Origin::Unknown { .. } => "origin unknown".to_owned(),
        Origin::Overridden { named, replaced } => format!(
            "set by plugin {named}, replacing {} ({})",
            match (&replaced.value, replaced.withheld) {
                (_, true) => "a withheld value",
                (Some(value), false) => value.as_str(),
                (None, false) => "nothing",
            },
            came_from(&replaced.from)
        ),
        Origin::Orphaned { named } => {
            format!("left by plugin {named}, which is no longer installed")
        }
    }
}

/// Why any of them could not be attributed, each reason given once.
///
/// Under the listing rather than on every line. The reasons are sentences and the
/// settings are many, and one repeated per row would bury the values somebody came
/// to read — but leaving the word *unknown* on the page with nothing behind it is
/// how it comes to read as a fault rather than as an honest answer.
fn unsettled(settings: &[SettingReport]) -> Lines {
    let mut lines = Lines::default();
    let mut said: Vec<&str> = Vec::new();
    for setting in settings {
        // The value a plugin replaced has an origin of its own, and an unknown one is
        // explained here as a setting's own is.
        let why = setting.origin.why().or(match &setting.origin {
            Origin::Overridden { replaced, .. } => replaced.from.why(),
            _ => None,
        });
        if let Some(why) = why {
            if !said.contains(&why) {
                said.push(why);
            }
        }
    }
    if said.is_empty() {
        return lines;
    }
    lines.spaced("Where a setting's origin is unknown:");
    for why in said {
        lines.put(format!("  {why}"));
    }
    lines
}

/// What a setting that has never been written reads as on the left of a difference.
///
/// Named rather than blank, because a blank left-hand side reads as a setting whose value is the
/// empty string — which is a different thing, and one the operator would act on differently.
const UNSET: &str = "(not set)";

/// What became of a proposed change, said in the words that follow from it.
///
/// A refusal carries its own reason, so the standing line says only that nothing
/// moved; the sentence underneath is the service's or the file format's, not this
/// renderer's paraphrase of one.
fn verdict(review: &Review, rehearsed: bool) -> Vec<String> {
    match review.stance {
        Stance::Applied => vec!["saved".to_owned()],
        // A rehearsal reports what it would do, so it must not claim it saved.
        Stance::Pending if rehearsed => vec!["would save".to_owned()],
        Stance::Pending => vec![
            "not saved: this change has consequences".to_owned(),
            "run it again with --confirm to apply it".to_owned(),
        ],
        Stance::Unchanged => vec!["already set to that — nothing saved".to_owned()],
        Stance::Blocked => {
            let mut said = vec!["not saved — nothing was changed".to_owned()];
            said.extend(
                review
                    .refusal
                    .as_ref()
                    .map(lemonfiber_core::error::Reason::to_the_operator),
            );
            said
        }
    }
}
