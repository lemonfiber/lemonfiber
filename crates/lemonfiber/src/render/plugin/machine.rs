//! What a plugin is doing on this machine, on a terminal.
//!
//! The operator's half of [`super`], and apart from it for the reason the two are
//! described apart there: an author is reading to find out what they may write down,
//! and an operator is reading to find out what a stranger's plugin has been allowed
//! to do here. The pages answer different questions out of different sources — one
//! reads the documents this build publishes, the other reads one machine's own record
//! — and the only thing they share is the shape a page is drawn in.
//!
//! **An install and the listing beneath it are one page.** Somebody who has just
//! installed something wants to see it among what they had, and a rehearsal that
//! showed only the new entry would not say what it is joining. So there is one
//! renderer and the tense is a field on the report.

use lemonfiber_core::app::putting_back::Reversal;
use lemonfiber_core::doctor::Verdict as Checked;
use lemonfiber_core::journal::{Action, Undo};
use lemonfiber_core::plugin::{
    Changing, Evidence, Installed, Installs, Overriding, Proving, Puts, Verdict, Verification,
};

use super::super::Lines;

mod answering;
pub(crate) use answering::taking;
mod demanded;
mod listed;
mod reaching;
mod removed;
mod reproved;
mod updated;
mod wired;

use reaching::reached;
use wired::{asking, contesting};

/// What is installed on this machine, and what installing one came to.
///
/// The install leads where there was one, because that is what the operator just
/// asked for and the listing beneath it is the context. A rehearsal says so in the
/// same breath as what it settled, rather than in a line somebody may not reach:
/// *this is what it would record* has to arrive with the record, not after it.
pub(crate) fn installs(report: &Installs) -> Lines {
    let mut lines = Lines::default();
    if let Some(install) = &report.install {
        // Whether the run acted, which is what the tense turns on rather than whether
        // it ended up recorded. An install that wrote its wiring, started the service
        // and asked its proofs did every one of those things, and reporting them as
        // what it *would* do describes a rehearsal that did not happen.
        let acted = install.recorded || install.reversed.is_some();
        lines.put(format!(
            "{} {}:",
            match (install.recorded, install.reversed.is_some()) {
                (true, _) => "Installed",
                (false, true) => "Did not install",
                (false, false) => "Would install",
            },
            named(&install.would)
        ));
        lines.put(format!("    from {}", listed::origin(&install.would)));
        lines.extend(services(&install.would, report.unproxied));
        lines.extend(contesting(&install.contests, install.recorded));
        lines.extend(asking(&install.asks, install.recorded));
        lines.extend(changes(&install.changes, acted));
        lines.extend(proving(&install.proofs, install.against, acted));
        lines.extend(verified(install.verified.as_ref()));
        lines.extend(secured(install.secured.as_deref()));
        // Read off `recorded` rather than off acting, and this is the one place the
        // two part. What is listed is what the plugin may change of the stack's, and
        // an install that went back changed none of it — the same as a rehearsal.
        lines.extend(overriding(&install.overrides, install.recorded));
        lines.extend(answering::recipes(&install.would.recipes));
        lines.extend(answering::taking(&install.taking, acted));
        lines.extend(answering::sharing(&install.sharing, acted));
        lines.extend(answering::granting(&install.would, acted));
        lines.extend(crate::render::credentials::ended(
            &install.ended,
            install.recorded,
            "    ",
        ));
        lines.extend(container(&install.would));
        lines.extend(crate::render::waiting::waiting(&install.waiting));
        lines.extend(awaiting(&install.awaits));
        if let Some(put_back) = &install.reversed {
            lines.extend(reversal(put_back));
        }
        if !acted {
            lines.extend(unanswered("install", report, install));
        }
        lines.spaced(shelf(report.installed.len()));
    } else if let Some(one) = &report.removal {
        lines.extend(removed::removal(one));
        if !one.removed {
            lines.extend(answering::unanswered(
                "remove",
                report.agreement.as_deref(),
                &[],
                report.rehearsed,
            ));
        }
        lines.spaced(shelf(report.installed.len()));
    } else if let Some(one) = &report.proof {
        lines.extend(reproved::proved(one));
        if !one.asked {
            lines.extend(answering::unanswered(
                "prove",
                report.agreement.as_deref(),
                &[],
                report.rehearsed,
            ));
        }
        lines.spaced(shelf(report.installed.len()));
    } else if let Some(one) = &report.demand {
        lines.extend(demanded::demanded(one));
        if one.ran.is_none() {
            lines.extend(answering::unanswered(
                "run",
                report.agreement.as_deref(),
                &lemonfiber_core::plugin::Recipe::approvals(std::slice::from_ref(&one.recipe)),
                report.rehearsed,
            ));
        }
        lines.spaced(shelf(report.installed.len()));
    } else if let Some(one) = &report.update {
        lines.extend(updated::updated(one));
        let acted = one.install.recorded || one.restored.is_some();
        if !acted {
            lines.extend(unanswered("update", report, &one.install));
        }
        lines.spaced(shelf(report.installed.len()));
    } else {
        lines.put(shelf(report.installed.len()));
    }
    lines.extend(crate::render::overlay::unvetted(report.unvetted.as_ref()));
    lines.extend(crate::render::moving::guards(&report.guards));
    for one in &report.installed {
        lines.spaced(format!("  {}", named(one)));
        lines.extend(listed::provenance(one, report));
        lines.extend(services(one, report.unproxied));
    }
    lines
}

/// Every change the install makes to the machine, said in the tense the run is in.
///
/// Said before the container rather than after it, because this is the shorter answer
/// and the one somebody rehearsing is reading for: *what does this put on my machine,
/// and where*. The container beneath it is the longer answer to what the thing may
/// then touch.
///
/// A plugin that writes nothing is not a thing the format admits — every install
/// places at least a document — so there is no empty case here to word.
fn changes(made: &[Changing], recorded: bool) -> Lines {
    let mut lines = Lines::default();
    lines.spaced(format!(
        "    What it {} on this machine:",
        if recorded { "put" } else { "would put" }
    ));
    for one in made {
        lines.put(format!(
            "      {} {}",
            match one.puts {
                Puts::Directory => "a directory ",
                Puts::Document => "a document  ",
                Puts::Key => "a key       ",
                Puts::Secrets => "secrets file",
                Puts::Starting => "a file      ",
                Puts::Upstream => "credentials ",
            },
            one.path
        ));
        for placeholder in &one.placeholders {
            lines.put(format!(
                "                     holding {}",
                placeholder.named()
            ));
        }
    }
    lines
}

/// What answering `install`'s offer would take, said on a `verb` that did not act.
fn unanswered(verb: &str, report: &Installs, install: &lemonfiber_core::plugin::Install) -> Lines {
    let asked = install.would.asked(&install.taking);
    answering::unanswered(
        verb,
        report.agreement.as_deref(),
        &asked.iter().map(String::as_str).collect::<Vec<_>>(),
        report.rehearsed,
    )
}

/// Every proof that has to hold, and on a run that asked them, what each came to.
///
/// A plugin that declares none says so rather than showing a heading with nothing
/// under it. The two are different facts and the empty heading reads as the listing
/// having failed.
///
/// **What answered is said once, under the whole list rather than beside each
/// verdict.** It is one fact about the run and repeating it per proof would be four
/// sentences where one is true — and leaving it out would let a verdict reached
/// against a recording read as one the service gave.
pub(super) fn proving(proofs: &[Proving], against: Option<Evidence>, recorded: bool) -> Lines {
    let mut lines = Lines::default();
    if proofs.is_empty() {
        lines.spaced("    It declares no proof, so nothing about it was established.");
        return lines;
    }
    lines.spaced(format!(
        "    What {} to hold for it:",
        if recorded { "had" } else { "would have" }
    ));
    for one in proofs {
        lines.put(format!("      {} — {}", one.proof, one.establishes));
        lines.put(format!(
            "        asks {}{}",
            one.asks,
            one.of
                .as_deref()
                .map_or_else(String::new, |service| format!(", of {service}"))
        ));
        lines.put(format!("        why  {}", one.why));
        if let Some(verdict) = &one.came_to {
            lines.put(format!("        {}", came_to(verdict)));
        }
    }
    match against {
        None => lines.put("      Nothing was asked: this is what a run would ask."),
        Some(Evidence::Service) => {
            lines.put("      Asked of the service itself, running on this machine.");
        }
        // Not reachable from an install, which asks the service and nothing else.
        // Written rather than left to a wildcard, because a wildcard is what would let
        // the weaker evidence be shown under the stronger sentence.
        Some(Evidence::Recordings) => {
            lines.put("      Asked of the recordings this plugin ships, and of no service.");
        }
    }
    lines
}

/// What one proof came to, in the words the verdict carries.
///
/// Unproven says what stopped it rather than that something did. An operator reading
/// *could not be run* has to go and find out which of a dozen things happened; the
/// verdict already knows, and the whole reason it is a case rather than a boolean is
/// so the reason travels with it.
fn came_to(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Passed => "held".to_owned(),
        Verdict::Failed { faults } => format!("did not hold: {}", faults.join("; ")),
        Verdict::Unproven { why } => format!("established nothing: {why}"),
        Verdict::Open { why } => format!("held, and left open: {why}"),
        Verdict::FailingAsDeclared { declared } => format!(
            "did not hold, as its manifest declares: {}",
            super::as_declared(declared)
        ),
    }
}

/// The forms a plugin waits for, none of them running once it was installed.
pub(super) fn awaiting(forms: &[String]) -> Lines {
    let mut lines = Lines::default();
    if !forms.is_empty() {
        lines.put(format!(
            "None of its forms is running, so its services were stopped again; they start \
             with {}.",
            forms.join(" or ")
        ));
    }
    lines
}

/// What asking the egress guard among its services to hold its control credential came
/// to, where it was more than held at once.
fn secured(said: Option<&str>) -> Lines {
    let mut lines = Lines::default();
    if let Some(said) = said {
        lines.spaced(format!("    {said}"));
    }
    lines
}

/// What the stack's own checks made of the install.
///
/// **The empty answer is the one worth wording, and it is the common one.** A run that
/// broke nothing has an empty list, and an empty list under a heading reads as the
/// checking having failed rather than as the checking having found nothing.
///
/// Both readings are shown for a check that moved, because *failing* on its own is the
/// half that gets a plugin blamed for a machine that was already like that — what makes
/// this the install's doing is that it was not failing an hour ago.
///
/// Nothing at all on a run that asked nothing, which is a rehearsal: a heading saying
/// the checks found nothing would be a claim about a reading that never happened.
fn verified(checked: Option<&Verification>) -> Lines {
    let mut lines = Lines::default();
    let Some(verification) = checked else {
        return lines;
    };
    lines.spaced("    What the stack's own checks made of it:");
    if verification.broke.is_empty() {
        lines.put("      Nothing it broke: every check that held before it holds after it.");
    }
    for one in &verification.broke {
        lines.put(format!("      {} — {}", one.now.check, one.now.title));
        lines.put(format!("        was  {}", stood(one.before.as_ref())));
        lines.put(format!("        now  {}", stood(Some(&one.now.verdict))));
    }
    for one in &verification.unsettled {
        lines.put(match (&one.now.verdict, &one.now.service) {
            (Checked::Warn(caveat), Some(service)) => format!(
                "      {} on {service}, a service it brings: {} — reported, and not counted \
                 against the install",
                one.now.check, caveat.summary
            ),
            _ => format!(
                "      {}: nothing could be told either way, so it is not counted against the \
                 install — {}",
                one.now.check,
                stood(Some(&one.now.verdict))
            ),
        });
    }
    lines
}

/// Where one check stood, in the words its verdict carries.
///
/// A check that produced no finding at all is said as *nothing was raised* rather than
/// as *passing*: the two are the same for the purpose of deciding, and they are not the
/// same thing to have read, because one of them is a check that did not run.
fn stood(verdict: Option<&Checked>) -> String {
    match verdict {
        None => "nothing was raised".to_owned(),
        Some(Checked::Pass { .. }) => "passing".to_owned(),
        Some(Checked::Skipped { reason }) => format!("not asked: {reason}"),
        Some(Checked::Warn(problem)) => format!("a warning: {}", problem.summary),
        Some(Checked::Fail(problem)) => format!("failing: {}", problem.summary),
        Some(Checked::Unverified { reason, .. }) => format!("could not be told: {reason}"),
    }
}

/// What putting a failed install back came to.
///
/// Said in the rollback layer's own two lists rather than summarised: what went back,
/// and what did not with the reason each is still standing. A summary is where an
/// operator with something left on their machine stops being told which thing.
pub(super) fn reversal(put_back: &Reversal) -> Lines {
    let mut lines = Lines::default();
    // The tense is the report's own flag rather than the caller's. A run that only said
    // what it would do and one that did it name the same changes, and a heading chosen
    // by whichever surface called this would be a second place for the two to disagree.
    let done = !put_back.rehearsed;
    lines.spaced(if done {
        "    It was put back:"
    } else {
        "    What would go back:"
    });
    for undo in &put_back.reversed {
        lines.put(format!("      {}", undone(undo)));
    }
    for left in &put_back.left {
        lines.put(format!(
            "      {} {} — {}",
            left.target,
            if done {
                "is still there"
            } else {
                "would be left"
            },
            left.because
        ));
    }
    if put_back.left.is_empty() {
        lines.put(if done {
            "      Nothing it wrote is left on the machine."
        } else {
            "      Nothing of its would be left on the machine."
        });
    }
    // What going back means beyond going back, which is neither of the two lists above:
    // it did not fail, so it is not what was left, and saying only that it went back
    // would send an operator looking for their files at an address that no longer
    // names them.
    for note in &put_back.noted {
        lines.put(format!("      {}", note.because));
    }
    lines
}

/// One thing a reversal put back, said as what it did rather than as what it undid.
fn undone(undo: &Undo) -> String {
    match &undo.action {
        Action::Delete { path } => format!("removed {path}"),
        Action::Withdraw { owner, path, .. } => format!("took {owner}'s region out of {path}"),
        Action::Rewind { path, .. } => format!("wrote {path} back as it was"),
        Action::Reseed { path, secret, .. } => {
            format!("wrote the old value of {secret} back into {path}")
        }
        Action::MoveBack { from, .. } => format!("moved {from} back"),
        Action::KeepCopy { to, .. } => format!("kept {to}"),
        // Every other shape is a change a plugin install never makes: it writes files
        // and regions and nothing else. Named rather than left to a wildcard so the day
        // one of them can appear here, somebody has to say what it reads as.
        Action::Remove { resource, .. } => format!("{resource} on {}", undo.target),
        Action::Restore { key, .. } => format!("put {key} back"),
        Action::RenameBack { from, to } => format!("moved {to} back to {from}"),
        Action::Repin { previous, .. } => format!("{} back to {previous}", undo.target),
        Action::Reconfigure { field, .. } => format!("put {field} back on {}", undo.target),
        Action::Revoke { name } => format!("revoked the key {name}"),
        Action::Reinstate { name } => format!("made the key {name} good again"),
        Action::RevokeDevice { name } => format!("revoked the device key {name}"),
        Action::PushEndpoint { name } => format!("left the push endpoint {name} as it stands"),
        Action::LeaveCleaned { path } => format!("left {path} cleaned out of the library"),
        Action::LetIn { member } => format!("left the device {member} let in as it stands"),
        Action::KeepMetadata { serial } => {
            format!("left the authenticator metadata numbered {serial} as it stands")
        }
        Action::ReinstateDevice { name } => format!("made the device key {name} good again"),
        Action::Resettle { name, .. } => format!("put the setting {name} back"),
        Action::Rehold { name, .. } => format!("put the secret {name} back"),
        Action::Regrant {
            plugin,
            grant,
            give: true,
        } => format!("granted {} to {plugin} again", grant.credential),
        Action::Regrant { plugin, grant, .. } => {
            format!(
                "ended {plugin}'s grant of {credential}; {plugin} may still hold it, and {} \
                 {credential} takes the copy back",
                lemonfiber_core::plugin::ROTATING,
                credential = grant.credential,
            )
        }
        Action::Leave { path } => format!("left the overlay {path} as it is"),
        Action::Unreplaced { service } => {
            format!("left the internal certificate of {service} as it is")
        }
        Action::Unmoved { service } => format!("left {service} on its plugin"),
        Action::Unrepinned => "left the certificate paired phones pin as it is".to_owned(),
        Action::Unsynced { curator } => format!("left {curator} as the quality sync left it"),
        Action::Unrouted { service } => {
            format!("left {service}'s way out of the machine as the apply handed it")
        }
        Action::Regrab { kind, title, .. } => format!(
            "grabbed the dropped release of {} title {title} again",
            kind.media_type()
        ),
        Action::Unask {
            unit, reference, ..
        } => format!(
            "asked the curator to remove the {} {reference}",
            unit.noun()
        ),
        Action::Run {
            service,
            running: true,
        } => format!("started {service} again"),
        Action::Run { service, .. } => format!("stopped {service} again"),
    }
}

/// Every bundled thing the plugin declares it will change.
///
/// **The empty case is the one worth wording, and it is the common one.** A plugin
/// that overrides nothing is a plugin that leaves the stack an operator already has
/// exactly as it is, which is the thing they most want to know and the thing a blank
/// section says least clearly. And what is listed here is the full extent rather than
/// a sample: a manifest may change a bundled setting only through a recipe, and a
/// recipe reaching one no `[[override]]` names is refused before anything is written.
fn overriding(overrides: &[Overriding], recorded: bool) -> Lines {
    let mut lines = Lines::default();
    if overrides.is_empty() {
        lines.spaced("    It changes nothing the stack ships, and may not.");
        return lines;
    }
    lines.spaced(format!(
        "    What of the stack's it {}, which is all it may:",
        if recorded { "changed" } else { "would change" }
    ));
    for one in overrides {
        lines.put(format!("      {}", one.setting));
        lines.put(format!("        {}", one.why));
    }
    lines
}

/// The container lemonfiber writes for what was installed.
///
/// Shown with the install rather than kept for whoever goes looking, because the
/// question it answers is the one an operator has before they trust a stranger's
/// plugin: *what is this thing allowed to touch.* A container definition is not
/// pleasant reading, and it is the only reading that answers that honestly — every
/// mount it can ever have is in it, and there is no second file adding to it.
///
/// Derived here rather than carried on the report. The record holds what installing
/// decided and this is what follows from it, so a field on the report would be a copy
/// of a derivation, free to disagree with the derivation the moment either moved.
///
/// Indented under the install like everything else it is shown beside, so the entry
/// reads as part of the answer rather than as a file somebody pasted into it.
fn container(one: &Installed) -> Lines {
    let mut lines = Lines::default();
    lines.spaced("    The container lemonfiber writes for it, from that and from nothing else:");
    for line in one
        .project_entries(&lemonfiber_core::project::Reading::bare())
        .lines()
    {
        lines.put(format!("      {line}"));
    }
    lines
}

/// How many are installed, said as a sentence rather than as a number.
///
/// None is its own sentence rather than a nought with a list after it: a heading
/// promising entries and then having none reads as a listing that failed.
fn shelf(installed: usize) -> String {
    match installed {
        0 => "No plugins are installed.".to_owned(),
        1 => "One plugin is installed:".to_owned(),
        many => format!("{many} plugins are installed:"),
    }
}

/// A plugin as it is named in a listing: its id and the version that was installed.
fn named(one: &Installed) -> String {
    format!("{} {}", one.plugin, one.version)
}

/// What each of a plugin's services was placed as.
///
/// The digest rather than the tag as the leading fact about what runs, because the
/// tag is a label its publisher can repoint and the digest is what is actually on
/// this machine. Both are shown: one is what an operator recognises and the other is
/// what they can check.
fn services(one: &Installed, unproxied: bool) -> Lines {
    let mut lines = Lines::default();
    for service in &one.services {
        lines.put(format!("    {}", service.service));
        lines.put(format!("      image   {} {}", service.image, service.tag));
        lines.put(format!("      digest  {}", service.digest));
        lines.put(format!("      config  {}", service.config_path));
        lines.put(format!("      reached {}", reached(service, unproxied)));
        if service.takes_data {
            lines.put("      library mounted".to_owned());
        }
    }
    lines
}

#[cfg(test)]
mod tests;
