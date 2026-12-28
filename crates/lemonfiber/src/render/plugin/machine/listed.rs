//! What each installed plugin is doing, beneath its services in the listing.
//!
//! The one read an operator makes when something about the stack surprises them, so
//! it says everything the record knows about a plugin in one place: where it came from
//! and whether anybody vouched for it, what it claims and fills, what it added and what
//! it stands in for, what it may change, where it may reach, what it holds, and when it
//! arrived. A line is left out where there is nothing to say — except where it came
//! from, whether it was reviewed and when it was installed, which are said for every
//! plugin because *not recorded* is itself the answer an operator needs.

use lemonfiber_core::plugin::{Fetchable, Installed, Installs, Provenance};

use super::super::super::Lines;

/// Where a plugin came from, and whether anybody vouched for it.
///
/// One sentence for the listing and for an install, rehearsed or not, so a plugin
/// nobody reviewed is said to be one at the moment it is installed and for as long as
/// it is listed, in the same words.
pub(super) fn origin(one: &Installed) -> String {
    // The first twelve of a commit, which is how git itself shortens one and plenty to
    // find it by; the whole of it is on the record for anything that reads the record.
    let at = one
        .revision
        .get(..12)
        .map(|short| format!(" at {short}"))
        .unwrap_or_default();
    let vouched = if one.declared.reviewed {
        format!(
            "reviewed: from the catalogue, signed by {}",
            or_unrecorded(&one.signed)
        )
    } else {
        "unreviewed: nobody vouched for it".to_owned()
    };
    format!("{}{at} — {vouched}", or_unrecorded(&one.from))
}

/// Everything the record says a plugin is doing.
pub(super) fn provenance(one: &Installed, report: &Installs) -> Lines {
    let (substituted, sources) = (&report.substituted, &report.sources);
    let mut lines = Lines::default();
    let declared = &one.declared;
    lines.put(format!("    from       {}", origin(one)));
    // Said only where it is not the ordinary case: a source that answered is what an
    // operator assumes, and one that did not is the news that it cannot be updated.
    match sources
        .iter()
        .find(|source| source.plugin == one.plugin)
        .map(|source| &source.standing)
    {
        Some(Fetchable::Unreachable { why }) => lines.put(format!(
            "    source     cannot be fetched, so it cannot be updated: {why}"
        )),
        Some(Fetchable::Unasked { why }) => {
            lines.put(format!("    source     not asked: {why}"));
        }
        _ => {}
    }
    lines.put(format!(
        "    installed  {}",
        one.installed_at.map_or_else(
            || "at a moment the record does not hold".to_owned(),
            |at| format!("at {}", at.said())
        )
    ));
    for image in &one.images {
        lines.put(match &image.held {
            Provenance::Signed { by } => format!("    image      {} signed by {by}", image.service),
            Provenance::Unproven { why } | Provenance::Refused { why } => format!(
                "    image      {} {} — {why}",
                image.service,
                image.held.as_str()
            ),
        });
    }
    if !declared.upstream.is_empty() {
        lines.put(format!(
            "    upstream   {} ({})",
            declared.upstream,
            or_unrecorded(&declared.license)
        ));
    }
    listed(&mut lines, "claims", &declared.claims);
    listed(&mut lines, "fills", &one.provides);
    if !one.contributions.is_empty() {
        lines.put(format!(
            "    adds       {} row{} to registers lemonfiber runs",
            one.contributions.len(),
            lemonfiber_error::plural::s(one.contributions.len())
        ));
    }
    for stands in substituted
        .iter()
        .filter(|stands| stands.plugin == one.plugin)
    {
        lines.put(format!(
            "    stands in  {} fills {}, because you chose it",
            stands.service, stands.capability
        ));
    }
    for answered in report
        .nonconforming
        .iter()
        .filter(|answered| answered.plugin == one.plugin)
    {
        lines.put(format!(
            "    outside    {} {} at {}: {} — it fills none of {} until a proof it passes \
             clears this",
            answered.capability,
            answered.operation,
            answered.at.said(),
            answered.why,
            answered.capability
        ));
    }
    for change in &declared.overrides {
        lines.put(format!(
            "    may change {} — {}",
            change.setting, change.why
        ));
    }
    listed(&mut lines, "reaches", &declared.reaches);
    for secret in &declared.secrets {
        lines.put(format!(
            "    holds      {} for {} — {}",
            secret.id, secret.of, secret.why
        ));
    }
    for offered in one.offered() {
        lines.put(format!(
            "    runs without {} until you give it, with {}",
            offered.secret.id,
            super::answering::given(one, &offered)
        ));
    }
    lines
}

/// One line naming everything in a list, or nothing where the list is empty.
fn listed(lines: &mut Lines, label: &str, named: &[String]) {
    if !named.is_empty() {
        lines.put(format!("    {label:<10} {}", named.join(", ")));
    }
}

/// A recorded value, or that the record does not hold one.
fn or_unrecorded(value: &str) -> &str {
    if value.is_empty() {
        "not recorded"
    } else {
        value
    }
}
