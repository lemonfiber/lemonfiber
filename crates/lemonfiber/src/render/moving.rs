//! A move in place on offer, named wherever a run would start or update the stack.

use lemonfiber_core::app::plugins::MoveOffered;
use lemonfiber_core::app::InstallOffered;
use lemonfiber_core::model::LifecycleReport;
use lemonfiber_core::update::run::Moved;
use lemonfiber_words::text::plain;

use super::Lines;

/// Each part this release runs as a plugin that the stack still runs itself and each plugin
/// installed at another copy than this release's, with the reading that takes them, or
/// nothing where none is on offer.
pub(crate) fn offered(moves: &[MoveOffered]) -> Lines {
    let mut lines = Lines::default();
    for one in moves {
        if let Some(from) = &one.from {
            lines.extend(behind(one, from));
            continue;
        }
        lines.spaced(format!(
            "On offer: this release runs {} as a plugin, and it still runs as the stack's own \
             service. Moving it keeps its container, configuration, data and credentials; \
             `lemonfiber update stack` shows the move, and confirming the update takes it.",
            one.plugin
        ));
        if let Some(adapter) = &one.configured_by {
            lines.put(format!(
                "Until it moves, {} runs without {adapter}, which writes the configuration it \
                 reads, so it starts without what that holds, the credentials it reaches other \
                 services with included.",
                one.service
            ));
        }
        lines.extend(crate::render::plugin::taking(&one.taking, false));
        lines.extend(crate::render::plugin::reaching(&one.reaching, false));
    }
    lines
}

/// A plugin installed at `from`, another copy than this release's, with what updating it
/// changes.
fn behind(one: &MoveOffered, from: &str) -> Lines {
    let mut lines = Lines::default();
    let shipped = one
        .shipped_in
        .as_ref()
        .map(|release| format!(", as lemonfiber {release} shipped it"))
        .unwrap_or_default();
    lines.spaced(format!(
        "On offer: {} is installed at {from}{shipped}, and this release ships a newer copy. It \
         keeps running as it is until then; `lemonfiber update stack` shows the update, and \
         confirming it brings the plugin along.",
        plain(&one.plugin),
    ));
    if let Some(why) = &one.withdrawn {
        lines.put(format!(
            "Its copy was withdrawn, so it is handed no credential until it is updated: {why}"
        ));
    }
    for change in &one.changes {
        lines.extend(crate::render::update::step(change));
    }
    if !one.interrupts.is_empty() {
        lines.put(format!(
            "Updating it stops {} once more, after the backup, until the new copy runs.",
            plain(&one.interrupts.join(", "))
        ));
    }
    if one
        .changes
        .iter()
        .any(|step| !step.irreversible && !step.refused)
    {
        lines.put("Once it is updated, `lemonfiber history` shows the update and what undoes it.");
    }
    lines.extend(crate::render::plugin::taking(&one.taking, false));
    lines.extend(crate::render::plugin::reaching(&one.reaching, false));
    lines
}

/// Each part this build carries that a start would install, offline, because its forms
/// hold it and this machine has never run it, and the offer that takes them all where it
/// is named, with the command `answering` it.
pub(crate) fn installing(installs: &[InstallOffered], answering: Option<(&str, &str)>) -> Lines {
    let mut lines = Lines::default();
    for one in installs {
        lines.spaced(match &one.why {
            None => format!(
                "On offer: this release runs {} as a plugin, and this machine has never run \
                 it. Starting installs it from this build, offline, before anything else of \
                 the form is written or started.",
                one.plugin
            ),
            Some(why) if !one.reaching.is_empty() => format!(
                "On offer: this release runs {} as a plugin, and no start installs it: {why}",
                one.plugin
            ),
            Some(why) => format!(
                "On offer: this release runs {} as a plugin, and its install could not be \
                 read: {why}",
                one.plugin
            ),
        });
        lines.extend(crate::render::plugin::taking(&one.taking, false));
    }
    if let Some((action, offer)) = answering.filter(|_| !installs.is_empty()) {
        let approving: String = installs
            .iter()
            .flat_map(|one| &one.approvals)
            .flat_map(|approval| [" --approve ", approval.as_str()])
            .collect();
        lines.put(format!(
            "Run the same `lemonfiber {action}` with `--offer {offer}`{approving} to install \
             and start."
        ));
    }
    lines
}

/// The `services` of other parts a start that installs what it offers starts again; nothing
/// where there are none.
pub(crate) fn restarting(services: &[String]) -> Lines {
    let mut lines = Lines::default();
    if !services.is_empty() {
        lines.spaced(format!(
            "Starting also starts {} again.",
            services.join(", ")
        ));
    }
    lines
}

/// What a start that answered none of the installs it offers says: that it wrote and
/// started nothing, and what is on offer, which is the whole of what it has to say.
/// Nothing for any other report.
pub(crate) fn unanswered(report: &LifecycleReport) -> Option<Lines> {
    if report.rehearsed || !report.command.is_empty() || report.installing.is_empty() {
        return None;
    }
    let mut lines = Lines::default();
    lines.put(format!(
        "{}: nothing was written or started — {}",
        report.action,
        if report.offer.is_some() {
            "an install is on offer"
        } else {
            "an install could not be read"
        }
    ));
    lines.extend(restarting(&report.restarts));
    lines.extend(installing(&report.installing, answering(report)));
    Some(lines)
}

/// What a first setup says of a start that answered none of the installs it offers: that the
/// settings are kept and nothing runs, what is on offer, and the commands that go on, each
/// whole. Nothing for any other report.
pub(crate) fn unstarted(report: &LifecycleReport) -> Option<Lines> {
    unanswered(report)?;
    let mut up = std::iter::once(report.action.as_str())
        .chain(report.plan.forms.iter().map(String::as_str))
        .map(super::typed)
        .collect::<Vec<_>>();
    let mut lines = Lines::default();
    let go_on = if let Some(offer) = &report.offer {
        lines.spaced(
            "Your settings are saved, and nothing runs yet: an install is on offer, and nobody \
             said yes to it.",
        );
        up.extend(["--offer".to_owned(), super::typed(offer)]);
        let approvals = report.installing.iter().flat_map(|one| &one.approvals);
        up.extend(approvals.flat_map(|approval| ["--approve".to_owned(), super::typed(approval)]));
        "To install and start, run:"
    } else {
        lines
            .spaced("Your settings are saved, and nothing runs yet: an install could not be read.");
        "Once what is said above is put right, run:"
    };
    lines.extend(restarting(&report.restarts));
    lines.extend(installing(&report.installing, None));
    lines.spaced(go_on);
    lines.put(format!("  {}", crate::context::whole(&up.join(" "))));
    lines.put("And once it runs, to connect the services to each other:");
    lines.put(format!("  {}", crate::context::whole("seed")));
    Some(lines)
}

/// What a rehearsed start offers to install, and the offer that takes it.
pub(crate) fn rehearsed(report: &LifecycleReport) -> Lines {
    if report.rehearsed {
        let mut lines = restarting(&report.restarts);
        lines.extend(installing(&report.installing, answering(report)));
        lines
    } else {
        Lines::default()
    }
}

/// The command a report's offer answers, and the offer.
fn answering(report: &LifecycleReport) -> Option<(&str, &str)> {
    report
        .offer
        .as_deref()
        .map(|offer| (report.action.as_str(), offer))
}

/// Each move in place and each update of a plugin a confirmed update took, or could not,
/// with why.
pub(crate) fn moved(moved: &[Moved]) -> Lines {
    let mut lines = Lines::default();
    for one in moved {
        if let Some(from) = &one.from {
            lines.extend(brought_along(one, from));
            continue;
        }
        lines.spaced(match &one.why {
            None if one.taken => format!(
                "Moved: {} now runs as its plugin in the place of the stack's own {}.",
                one.plugin, one.service
            ),
            why => format!(
                "Not moved: {} still runs as the stack's own service{}.",
                one.service,
                why.as_ref()
                    .map(|why| format!(", because {}", why.to_the_operator()))
                    .unwrap_or_default()
            ),
        });
    }
    lines
}

/// A plugin installed at `from` that a run updated to this release's copy, has still to
/// update, or could not update, with why.
fn brought_along(one: &Moved, from: &str) -> Lines {
    let mut lines = Lines::default();
    let plugin = plain(&one.plugin);
    lines.spaced(match &one.why {
        None if one.taken => {
            format!("Updated: {plugin} runs the copy this release ships, in place of {from}.")
        }
        None => format!(
            "To update: {plugin}, installed at {from}, moves to the copy this release ships with \
             the next run that leaves the stack running, for good and with no yes of its own."
        ),
        Some(why) => format!(
            "Not updated: {plugin} stays at {from}, because {}.",
            why.to_the_operator()
        ),
    });
    lines
}

/// Each of lemonfiber's own guards a run moved onto its plugin or to this release's copy of
/// it for good, has still to move, or could not move, with why.
pub(crate) fn guards(guards: &[Moved]) -> Lines {
    let mut lines = Lines::default();
    for one in guards {
        if let Some(from) = &one.from {
            lines.extend(brought_along(one, from));
            continue;
        }
        lines.spaced(match &one.why {
            None if one.taken => format!(
                "Moved for good: {} now runs as its plugin in the place of the stack's own {}. \
                 Neither an undo nor a removal puts it back.",
                one.plugin, one.service
            ),
            None => format!(
                "To move: {} moves onto its plugin {} with the next run that leaves the stack \
                 running, for good and with no yes of its own.",
                one.service, one.plugin
            ),
            Some(why) => format!(
                "Not moved: {} still runs as the stack's own service, because {}. It stays \
                 on offer for the next run that leaves the stack running.",
                one.service,
                why.to_the_operator()
            ),
        });
    }
    lines
}

#[cfg(test)]
mod tests;
