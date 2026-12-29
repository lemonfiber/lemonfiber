//! What this machine keeps running, said so that installed and running are two things,
//! and how the stack runs without lemonfiber at all.
//!
//! The whole point of the reading is that a written definition is not a running
//! command, so no line here says one where it means the other. A state the manager
//! would not confirm reads as unconfirmed and never as working, and a command
//! nothing is keeping says outright that it stops when its window closes.

use lemonfiber_core::app::Hostable;
use lemonfiber_core::model::{
    BackgroundJob, Changed, HostedCommand, HostedWakes, Hosting, HostingReport, StackReport,
    StackSource, WakesState,
};

use super::Lines;
use lemonfiber::setting_up::Background;

/// What this machine keeps running, and what this run did about it.
pub(super) fn hosting(report: &HostingReport) -> Lines {
    let mut lines = Lines::default();

    if let Some(changed) = &report.changed {
        said(&mut lines, changed, &report.commands);
        lines.put(String::new());
    }

    lines.put(format!(
        "this machine's way of keeping things running: {}",
        report.manager.named()
    ));
    for command in &report.commands {
        lines.put(String::new());
        described(&mut lines, command);
    }
    if let Some(caveat) = &report.caveat {
        lines.spaced(caveat.clone());
    }
    if let Some(instruction) = &report.instruction {
        lines.spaced(instruction.clone());
    }
    lines
}

/// What this run did, before anything is said about what now stands.
fn said(lines: &mut Lines, changed: &Changed, commands: &[HostedCommand]) {
    let name = &changed.name;
    match (changed.installed, changed.rehearsed) {
        (true, true) => lines.put(format!(
            "would install {name}, and nothing has been written"
        )),
        (true, false) => {
            lines.put(format!("installed {name}"));
            lines.put(started(changed, commands));
        }
        (false, true) if changed.touched.is_empty() => {
            lines.put(format!(
                "nothing is installed for {name}, so nothing would go"
            ));
        }
        (false, true) => lines.put(format!("would remove {name}, and nothing has been removed")),
        (false, false) if changed.touched.is_empty() => {
            lines.put(format!(
                "nothing was installed for {name}, so nothing was removed"
            ));
        }
        (false, false) => lines.put(format!("removed {name}")),
    }
    for path in &changed.touched {
        lines.put(format!("  {}", path.display()));
    }
    if let Some(forms) = &changed.forms {
        lines.put(format!("  guards: {}", over(forms)));
    }
    if let Some(before) = &changed.forms_before {
        lines.put(format!("  guarded before: {}", over(before)));
    }
}

/// The forms a guard guards, or that none was started yet for it to follow.
fn over(forms: &[String]) -> String {
    if forms.is_empty() {
        "none was started yet".to_owned()
    } else {
        forms.join(", ")
    }
}

/// Whether installing `changed` started it, and how it stands now among `commands`.
fn started(changed: &Changed, commands: &[HostedCommand]) -> String {
    let name = &changed.name;
    if !changed.started {
        return format!("it did not start — {name} is installed and not running");
    }
    let over = commands
        .iter()
        .any(|one| one.name == *name && one.standing == Hosting::Stopped);
    match Hostable::named(name) {
        Some(what) if over && what.runs_once() => {
            format!("started it — {name} is over once its work is done, and is not running now")
        }
        _ if over => format!("started it — {name} is not running now"),
        _ => format!("started it — {name} is running now"),
    }
}

/// One command, and what stands between it and the machine.
fn described(lines: &mut Lines, command: &HostedCommand) {
    lines.put(format!("{} — {}", command.name, command.guarantees));
    lines.put(format!("  {}", stands(command.standing)));
    if let Some(runs) = &command.runs {
        lines.put(format!("  runs: {runs}"));
    } else {
        lines.put(format!("  would run: {}", command.command));
    }
    if let Some(missing) = &command.missing {
        lines.put(format!(
            "  the program it names is not there any more: {}",
            missing.display()
        ));
    }
    if let Some(forms) = &command.forms {
        lines.put(if command.follows {
            format!("  guards the forms last started: {}", over(forms))
        } else {
            format!("  guards: {}", over(forms))
        });
    }
    if let Some(wakes) = &command.wakes {
        woke(lines, wakes);
    }
    if let Some(output) = &command.output {
        lines.put(format!("  what it says is written to {}", output.display()));
    }
    if let Some(definition) = &command.definition {
        lines.put(format!("  installed as {}", definition.display()));
    }
}

/// Whether one wakes on time, when it last did, and why its last wake came to nothing
/// where it did.
fn woke(lines: &mut Lines, wakes: &HostedWakes) {
    lines.put(format!(
        "  {}, {}",
        match wakes.state {
            WakesState::OnTime => "does its work on time",
            WakesState::Late => "has stopped doing its work on time",
            WakesState::Unknown => "whether it does its work on time is not known",
        },
        wakes.last_completed.map_or_else(
            || "and has not done it yet".to_owned(),
            |at| format!("and last did it at {}", at.said())
        )
    ));
    if let Some(missed) = &wakes.missed {
        lines.put(format!("  its last wake came to nothing: {}", missed.why));
    }
}

/// What one state means, in the words somebody reading it needs.
const fn stands(standing: Hosting) -> &'static str {
    match standing {
        Hosting::NotHosted => {
            "nothing is keeping this running — it stops when the window it was started in closes"
        }
        Hosting::Hosted => "this machine is keeping it running",
        Hosting::InstalledUnverified => {
            "installed, and this machine would not say whether it is running — so do not \
             count on it until it does"
        }
        Hosting::Stopped => "installed, and not running",
        Hosting::Orphaned => "installed against a program that has since moved, so it runs nothing",
        Hosting::Unsupported => {
            "nothing here can keep this running — it stops when the window it was started in \
             closes"
        }
    }
}

/// What setup asked this machine to keep running, how each stands, and what goes without it
/// where it is not installed.
pub(crate) fn background(background: &Background) -> Lines {
    let mut lines = Lines::default();
    for job in &background.jobs {
        lines.put(String::new());
        kept(&mut lines, job);
    }
    if !background.read_as_no.is_empty() {
        lines.spaced(format!(
            "Read as a no, because it was not given: {}.",
            background.read_as_no.join(", ")
        ));
    }
    lines
}

/// One job setup asked about: whether it is installed and runs, or what goes without it and
/// what installs it.
fn kept(lines: &mut Lines, job: &BackgroundJob) {
    let once = Hostable::named(&job.name).is_some_and(Hostable::runs_once);
    lines.put(format!(
        "{}: {}",
        if once {
            "Bringing the stack back after a restart"
        } else {
            "Keeping watch in the background"
        },
        match (job.standing, job.wanted) {
            (Hosting::NotHosted | Hosting::Unsupported, true) => "could not be installed",
            (Hosting::NotHosted | Hosting::Unsupported, false) => "no",
            (Hosting::Hosted | Hosting::Stopped, _) if once => "installed, and runs at each start",
            (standing, _) => stands(standing),
        }
    ));
    if let Some(why) = &job.why {
        lines.put(format!("  why: {why}"));
    }
    if let Some(lacking) = &job.lacking {
        lines.put(format!("  without it: {lacking}"));
        lines.put(format!("  to install it: {}", job.command));
    }
}

/// How the stack runs without lemonfiber: whose stack it is, where it is written, the
/// words that start it, and what those words alone leave out.
pub(super) fn underneath(report: &StackReport) -> Lines {
    let mut lines = Lines::default();
    lines.put(match &report.source {
        StackSource::Bundled => "The stack this build ships.".to_owned(),
        StackSource::Own(path) => format!("Your own stack, from {path}."),
    });
    lines.put(format!("  Project   {}", report.project));
    lines.put(format!("  Settings  {}", report.env));
    lines.spaced("Without lemonfiber running, this starts it:");
    lines.put(format!("  {}", report.plain_up.join(" ")));
    lines.spaced(format!(
        "Every action runs without a question as {}.",
        report.non_interactive.form
    ));
    if !report.exceptions.is_empty() {
        lines.spaced("Those words alone leave out:");
        for exception in &report.exceptions {
            lines.put(format!("  {}   {}", exception.part, exception.because));
        }
    }
    lines
}

#[cfg(test)]
mod tests;
