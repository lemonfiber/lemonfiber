//! What this stack wires to what, on a terminal.
//!
//! The capability leads each line rather than the service, because that is the thing
//! the link is about: what this asks for is the durable fact, and which service
//! answers it today is the part that can change. A listing that led with the service
//! would read as the old wiring with extra words.
//!
//! A by-name link is shown as one, with its reason. That is the whole point of the
//! exception being written down: an operator reading twenty links needs to see at a
//! glance which one is deliberate, and why, rather than reading it as the one nobody
//! got round to converting.
//!
//! What nothing fills is repeated at the bottom, naming what asked. A stack with one
//! broken link among twenty working ones is a stack whose problem is a line in a
//! list, and a reader who had to spot it is the reason nobody would.

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{SubstitutionReport, WiringReport};
use lemonfiber_core::platform::HOST_OS;
use lemonfiber_core::wiring::{Reaches, Settled, Unfilled, Whose, Wired};
use lemonfiber_error::plural::s;

use super::Lines;

/// What the listing is, said before it.
const HEADING: &str = "What this stack wires to what:";

/// What the unfilled asks are, said before them.
const NOTHING_FILLS: &str = "Asked for, and nothing fills it:";

/// What an operator is shown of how the stack is wired, or of one part put in another's place.
pub(super) fn shown(outcome: &Outcome) -> Lines {
    match outcome {
        Outcome::Wiring(report) => wired(report),
        Outcome::Substitution(report) => substituted(report),
        _ => Lines::default(),
    }
}

/// Every link, and what nothing fills.
pub(crate) fn wired(report: &WiringReport) -> Lines {
    let mut lines = Lines::default();
    lines.put(HEADING);
    if report.wired.is_empty() {
        lines.put("  This stack declares no wiring.");
    }
    for link in &report.wired {
        lines.extend(entry(link));
    }
    lines.extend(counted(report));
    lines.extend(missing(&report.unfilled));
    lines
}

/// One link: who asks, what for, and what answers.
fn entry(link: &Wired) -> Lines {
    let mut lines = Lines::default();
    match &link.reaches {
        Reaches::Asked {
            capability,
            services,
            settled,
            origins,
            native,
            files,
            media_types,
        } => {
            lines.spaced(format!(
                "  {} asks for {capability}{}{}",
                asker(link),
                lemonfiber_core::wiring::Unfilled::filing(files.as_deref(), media_types),
                talking(
                    native
                        .as_ref()
                        .map(lemonfiber_core::wiring::Apis::said)
                        .as_deref()
                )
            ));
            lines.put(format!("    reaches  {}", reached(services, origins)));
            for said in settling(settled) {
                lines.put(format!("    {said}"));
            }
        }
        Reaches::ByName { service, why } => {
            lines.spaced(format!("  {} is wired to {service} by name", link.by));
            lines.put(format!("    why      {why}"));
        }
    }
    lines
}

/// The upstream's own API an ask talks in, as the words following what it asks for.
pub(super) fn talking(native: Option<&str>) -> String {
    native.map_or_else(String::new, |api| format!(" in {api}"))
}

/// The service an ask runs from, beside the plugin that brought it where one did.
fn asker(link: &Wired) -> String {
    match &link.origin {
        lemonfiber_core::origin::Origin::Bundled => link.by.clone(),
        other => format!("{} ({})", link.by, from(Some(other))),
    }
}

/// What an ask reaches, or that it reaches nothing, each beside where it came from.
///
/// Beside the name rather than in a column of its own, because reading the one and
/// reading the other has to be the same act: an operator who never thought to ask
/// whether a plugin is involved is the one this is for.
pub(super) fn reached(
    services: &[String],
    origins: &std::collections::BTreeMap<String, lemonfiber_core::origin::Origin>,
) -> String {
    match services {
        [] => "nothing".to_owned(),
        named => named
            .iter()
            .map(|service| format!("{service} ({})", from(origins.get(service))))
            .collect::<Vec<String>>()
            .join(", "),
    }
}

/// Where one service came from, in the words a listing uses.
///
/// A service the answer names no origin for is said to be of unknown origin rather
/// than left bare, which would read as this build's own.
fn from(origin: Option<&lemonfiber_core::origin::Origin>) -> String {
    match origin {
        Some(lemonfiber_core::origin::Origin::Plugin { named }) => format!("plugin {named}"),
        // The vocabulary's own word for every other origin — `bundled` for the stack's —
        // so this is one more reader of it rather than a second list of the words.
        Some(other) => other.as_str().to_owned(),
        None => "unknown".to_owned(),
    }
}

/// How the ask was settled, where that is worth a line of its own.
///
/// Nothing for the ordinary case. One claimant and nothing to settle is what most
/// links are, and a line saying so on every one of them would bury the three that
/// somebody has to act on.
pub(super) fn settling(settled: &Settled) -> Vec<String> {
    match settled {
        Settled::Outright => Vec::new(),
        Settled::Each => vec!["reaching  every service that fills it".to_owned()],
        Settled::Contested { claimants } => vec![
            format!(
                "contested {} claim it: {}",
                claimants.len(),
                claimants.join(", ")
            ),
            "          choose one with `lemonfiber wiring fill`".to_owned(),
        ],
        Settled::Chosen { whose, why, over } => {
            let by = match whose {
                Whose::Stack => "the stack's choice",
                Whose::Operator => "your choice",
            };
            let mut said = vec![format!("chosen    {by}, over {}", over.join(", "))];
            said.extend(why.iter().map(|reason| format!("          {reason}")));
            said
        }
        Settled::Unfilled => vec!["unfilled  nothing in this stack provides it".to_owned()],
        Settled::Declined { over } => std::iter::once("declined  your choice, nothing fills it")
            .map(str::to_owned)
            .chain((!over.is_empty()).then(|| format!("          over {}", over.join(", "))))
            .collect(),
    }
}

/// How many links there are, and how many of them are by name.
fn counted(report: &WiringReport) -> Lines {
    let mut lines = Lines::default();
    if report.wired.is_empty() {
        return lines;
    }
    let by_name = report
        .wired
        .iter()
        .filter(|link| matches!(link.reaches, Reaches::ByName { .. }))
        .count();
    let total = report.wired.len();
    lines.spaced(format!(
        "{total} link{}, {} of them by name.",
        s(total),
        by_name
    ));
    lines
}

/// Every ask nothing fills, each naming what asked for it.
fn missing(unfilled: &[Unfilled]) -> Lines {
    let mut lines = Lines::default();
    if unfilled.is_empty() {
        return lines;
    }
    lines.spaced(NOTHING_FILLS);
    for one in unfilled {
        lines.put(format!("  {} — asked for by {}", one.capability, one.by));
    }
    lines
}

/// What a substitution did, or would do.
pub(crate) fn substituted(report: &SubstitutionReport) -> Lines {
    let made = &report.substitution;
    let mut lines = Lines::default();
    let verb = if report.applied {
        "now fills"
    } else {
        "would fill"
    };
    lines.put(format!("{} {verb} {}.", made.now, made.capability));
    if let Some(was) = &made.was {
        lines.put(format!("  was      {was}"));
    }
    lines.put(format!("  asked by {}", made.asked_by.join(", ")));
    if let Some(why) = &made.why {
        lines.put(format!("  because  {why}"));
    }
    lines.extend(signing(made, report.applied));
    lines.extend(cost(&made.leaves_unfilled, report.applied));
    lines.extend(behind(made, report.applied));
    if let Some(signing_in) = &report.signing_in {
        lines.spaced(signing_in.as_str());
    }
    lines.extend(parts(report));
    for note in &report.noted {
        lines.spaced(format!("{note}."));
    }
    lines.extend(super::overlay::unvetted(report.unvetted.as_ref()));
    lines.extend(super::moving::guards(&report.guards));
    lines.extend(super::left_over::watched(report.watched.as_deref()));
    lines.extend(super::left_over::unsettled(&report.unsettled));
    lines.extend(super::credentials::ended(&report.ended, report.applied, ""));
    if !report.applied {
        lines.extend(answering(report));
    }
    lines
}

/// What goes along with the choice about signing in.
fn signing(made: &lemonfiber_core::wiring::Substitution, applied: bool) -> Lines {
    let mut lines = Lines::default();
    let moves = if applied { "moved" } else { "moves" };
    for one in &made.along {
        lines.put(format!(
            "  along    signing in {moves} to {} as well ({})",
            one.called, one.capability
        ));
    }
    lines
}

/// The name to answer with, under what the change would cost, so nobody reaches it
/// without passing that.
fn answering(report: &SubstitutionReport) -> Lines {
    let made = &report.substitution;
    let mut lines = Lines::default();
    lines.spaced(if report.rehearsed {
        "Nothing was written, because this was a rehearsal. To make the change, answer \
         this offer by name:"
    } else {
        "Nothing has been changed. To make the change, answer this offer by name:"
    });
    let reason = made
        .why
        .as_deref()
        .map(|why| format!(" --reason {}", quoted(why)))
        .unwrap_or_default();
    lines.put(format!(
        "  lemonfiber wiring fill {} {}{reason} --offer {}",
        made.capability, made.now, report.agreement
    ));
    lines
}

/// Each part the change stops or starts, and each it could not.
fn parts(report: &SubstitutionReport) -> Lines {
    let made = &report.substitution;
    let mut lines = Lines::default();
    let (stops, starts) = if report.applied {
        ("  stopped  ", "  started  ")
    } else {
        ("  stops    ", "  starts   ")
    };
    for part in &made.stops_called {
        lines.put(format!("{stops}{part}, its configuration and data kept"));
    }
    for part in &made.starts_called {
        lines.put(format!("{starts}{part}"));
    }
    for service in &report.restarts {
        lines.put(if report.applied {
            format!("  again    {service} was stopped and started again")
        } else {
            format!("  again    {service} is stopped and started again")
        });
    }
    lines.extend(super::again::said(&report.created_again, !report.applied));
    if !report.unran.is_empty() {
        lines.spaced("These did not stop or start, and the choice stands:");
        for one in &report.unran {
            lines.put(format!(
                "  {} — {}",
                one.service,
                one.because.to_the_operator()
            ));
        }
    }
    lines
}

/// `said` as an operator types it at this machine's shell.
pub(crate) fn typed(said: &str) -> String {
    lemonfiber_platform::shell::typed(said, HOST_OS)
}

/// Words an operator typed, quoted so this machine's shell hands them back as one argument.
pub(super) fn quoted(said: &str) -> String {
    lemonfiber_platform::shell::quoted(said, HOST_OS)
}

/// What the change leaves with nothing filling it, said before it is agreed to.
fn cost(leaves: &[Unfilled], applied: bool) -> Lines {
    let mut lines = Lines::default();
    if leaves.is_empty() {
        return lines;
    }
    let said = if applied {
        "This left nothing filling:"
    } else {
        "This would leave nothing filling:"
    };
    lines.spaced(said);
    for one in leaves {
        lines.put(format!("  {} — asked for by {}", one.capability, one.by));
    }
    lines
}

/// What the part a substitution stops holds that its replacement is not carried.
fn behind(made: &lemonfiber_core::wiring::Substitution, applied: bool) -> Lines {
    let mut lines = Lines::default();
    let Some(was) = made
        .was
        .as_deref()
        .filter(|_| !made.leaves_behind.is_empty())
    else {
        return lines;
    };
    let said = if applied {
        format!("Stays with {was} and did not carry over to {}:", made.now)
    } else {
        format!("Stays with {was} and would not carry over to {}:", made.now)
    };
    lines.spaced(said);
    for one in &made.leaves_behind {
        lines.put(format!("  {one}"));
    }
    lines
}

#[cfg(test)]
mod tests;
