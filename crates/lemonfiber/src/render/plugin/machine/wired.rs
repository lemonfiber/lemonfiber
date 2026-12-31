//! What an install or an update does to the wiring.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_core::wiring::{Contest, StandingBy};

use super::super::super::Lines;

/// The command that has `service` fill `capability`.
fn choosing(capability: &str, service: &str) -> String {
    format!("        lemonfiber wiring fill {capability} {service}")
}

/// What the install leaves to nobody until somebody chooses: what did it until then, what
/// reaches nothing now, and the command of each choice; and apart from that, what goes on as
/// it was last told and takes no change. Nothing where it leaves nothing so.
pub(super) fn contesting(contests: &[Contest], recorded: bool) -> Lines {
    let (going_on, stopping): (Vec<&Contest>, Vec<&Contest>) =
        contests.iter().partition(|one| one.goes_on);
    let does = if recorded { "does" } else { "would do" };
    let stops = if recorded {
        "did this and has stopped"
    } else {
        "does this now and would stop"
    };
    let takes = if recorded { "takes" } else { "would take" };
    let mut lines = unsettled(
        &stopping,
        &format!("What nothing {does} until you choose:"),
        (stops, recorded),
    );
    lines.extend(unsettled(
        &going_on,
        &format!("What {takes} no change until you choose:"),
        ("goes on as it was last told", recorded),
    ));
    lines
}

/// `contests` under `heading`, each capability with what asks for it, how what fills it now
/// `fares`, what stops until one is chosen, which it did where that is `recorded`, and the
/// command of each choice.
fn unsettled(contests: &[&Contest], heading: &str, (fares, recorded): (&str, bool)) -> Lines {
    let mut lines = Lines::default();
    if contests.is_empty() {
        return lines;
    }
    lines.spaced(format!("    {heading}"));
    let mut capabilities: BTreeMap<&str, Vec<&Contest>> = BTreeMap::new();
    for one in contests {
        capabilities
            .entry(one.capability.as_str())
            .or_default()
            .push(one);
    }
    for (capability, asked) in capabilities {
        let by: Vec<&str> = asked.iter().map(|one| one.by.as_str()).collect();
        lines.put(format!(
            "      {capability}, asked for by {}",
            by.join(", ")
        ));
        let stopping: Vec<&str> = asked
            .iter()
            .filter(|one| one.stops)
            .map(|one| one.by.as_str())
            .collect();
        if stopping.is_empty() {
            if let Some(now) = asked.iter().find_map(|one| one.now.as_ref()) {
                lines.put(format!("        {} {fares}", now.called));
            }
        } else {
            lines.put(format!(
                "        {} {} until you choose: it reaches the internet only from inside one \
                 guard, and never without",
                stopping.join(", "),
                if recorded { "stopped" } else { "would stop" }
            ));
        }
        let offered: BTreeSet<&str> = asked
            .iter()
            .flat_map(|one| one.candidates.iter().map(|one| one.service.as_str()))
            .collect();
        for service in offered {
            lines.put(choosing(capability, service));
        }
    }
    lines
}

/// What the plugin can do and another service goes on doing until somebody chooses the
/// plugin's, with the command that does; nothing where it can do nothing so.
pub(super) fn standing_by(standing_by: &[StandingBy]) -> Lines {
    let mut lines = Lines::default();
    if standing_by.is_empty() {
        return lines;
    }
    lines.spaced("    What it can do, and does nothing for until you choose it:");
    for one in standing_by {
        let (filler, candidate) = (&one.filler.called, &one.candidate);
        lines.put(format!(
            "      {}, which {filler} goes on doing",
            one.capability
        ));
        if one.running == Some(false) {
            lines.put(format!(
                "        {filler} is not running, so nothing does this until you start {filler} \
                 or choose {}",
                candidate.called
            ));
        }
        lines.put(choosing(&one.capability, &candidate.service));
    }
    lines
}

/// Every ask the plugin's services make, with what each reaches and how that is settled.
pub(super) fn asking(asks: &[lemonfiber_core::wiring::Wired], recorded: bool) -> Lines {
    let mut lines = Lines::default();
    if asks.is_empty() {
        return lines;
    }
    lines.spaced(format!(
        "    What it {} for:",
        if recorded { "asks" } else { "would ask" }
    ));
    for link in asks {
        match &link.reaches {
            lemonfiber_core::wiring::Reaches::Asked {
                capability,
                services,
                settled,
                origins,
                native,
                files,
                media_types,
            } => {
                lines.put(format!(
                    "      {} asks for {capability}{}{}, reaching {}",
                    link.by,
                    lemonfiber_core::wiring::Unfilled::filing(files.as_deref(), media_types),
                    super::super::super::wiring::talking(
                        native
                            .as_ref()
                            .map(lemonfiber_core::wiring::Apis::said)
                            .as_deref()
                    ),
                    super::super::super::wiring::reached(services, origins)
                ));
                for said in super::super::super::wiring::settling(settled) {
                    lines.put(format!("        {said}"));
                }
            }
            lemonfiber_core::wiring::Reaches::ByName { service, .. } => {
                lines.put(format!("      {} is wired to {service} by name", link.by));
            }
        }
    }
    lines
}
