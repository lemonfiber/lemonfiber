//! What a removal would take, on a terminal.
//!
//! The list leads, because it is the whole point: an operator agreeing to a summary
//! is agreeing to something they cannot check, and the list is what they can. Each
//! line says what it is, what it occupies, and — where it is being left — why.
//!
//! What is kept comes with it rather than after it. The sentence somebody has to have
//! read before they agree is that their library survives, and putting it below the
//! list is putting it where a long list buries it.

use lemonfiber_core::instant::Instant;
use lemonfiber_core::uninstall::{Backups, Item, Manifest, Removal, Sort, Uninstall, Unseen};
use lemonfiber_error::plural::s;
use lemonfiber_words::bytes::humanize;

use super::Lines;

/// What a removal would come to, or what it came to.
pub(crate) fn removal(report: &Uninstall) -> Lines {
    let mut lines = manifest(&report.manifest);
    let jobs = report.manifest.items.iter();
    let jobs: Vec<&str> = jobs
        .filter(|item| item.sort == Sort::Job)
        .map(|item| item.name.as_str())
        .collect();
    lines.extend(became(&report.removal, &jobs, report.unseen.is_some()));
    if let Some(unseen) = &report.unseen {
        lines.extend(maybe_left(unseen));
    }
    lines.extend(super::left_over::still_going(&report.still_going));
    lines
}

/// The list, and everything an operator reads before deciding on it.
fn manifest(manifest: &Manifest) -> Lines {
    let mut lines = Lines::default();
    if let Some(left) = manifest.backups.as_ref().filter(|left| left.alone) {
        lines.put(only(left));
    }
    lines.put(format!("Removing `{}` takes:", manifest.tier.name()));
    lines.put(format!("  {}", manifest.removes));
    lines.spaced("And leaves:");
    lines.put(format!("  {}", manifest.keeps));

    if manifest.items.is_empty() {
        lines.spaced("Nothing of this was found on this machine.");
    } else {
        lines.spaced(format!(
            "{} — {} to be got back:",
            counted(manifest),
            humanize(manifest.bytes)
        ));
        for item in &manifest.items {
            lines.extend(line(item));
        }
    }

    lines.extend(beside(manifest));
    lines.extend(waiting(manifest));
    lines.extend(unread(manifest));
    lines.extend(outside(manifest));
    lines
}

/// How many lines are going, and how many are being left.
fn counted(manifest: &Manifest) -> String {
    let going = manifest.items.iter().filter(|item| item.goes()).count();
    let kept = manifest.items.len().saturating_sub(going);
    if kept == 0 {
        return format!("{going} to remove");
    }
    format!("{going} to remove, {kept} left where they are")
}

/// One line of the list.
fn line(item: &Item) -> Lines {
    let mut lines = Lines::default();
    let size = item
        .bytes
        .map(|bytes| format!("  ({})", humanize(bytes)))
        .unwrap_or_default();
    lines.put(format!(
        "  {} {}{size}",
        if item.goes() { "-" } else { "·" },
        item.name
    ));
    lines.put(format!("      {}", item.what));
    if let Some(why) = &item.kept {
        lines.put(format!("      kept: {why}"));
    }
    if item.secret {
        lines.put("      holds a credential, which removing destroys");
    }
    lines
}

/// What is beneath the data location that the stack did not put there, and what the
/// volume is.
fn beside(manifest: &Manifest) -> Lines {
    let mut lines = Lines::default();
    if let Some(volume) = &manifest.volume {
        lines.spaced(format!("Note: {volume}."));
    }
    if manifest.foreign.is_empty() {
        return lines;
    }
    lines.spaced("Beneath the data location, and not the stack's:");
    for found in &manifest.foreign {
        lines.put(format!(
            "  {} — {} file{} ({})",
            found.at,
            found.files,
            s(usize::try_from(found.files).unwrap_or(usize::MAX)),
            humanize(found.bytes)
        ));
    }
    lines.put("  The data location is not removed as one tree while these are there.");
    lines
}

/// What is still coming down, and the backup offered before anything goes.
fn waiting(manifest: &Manifest) -> Lines {
    let mut lines = Lines::default();
    if !manifest.coming.is_empty() {
        lines.spaced("Still coming down — stopping now interrupts these:");
        for coming in &manifest.coming {
            lines.put(format!("  {} ({}%)", coming.name, coming.progress));
        }
    }
    lines.extend(super::downloads::silent(&manifest.coming_unread));
    if !manifest.coming.is_empty() || !manifest.coming_unread.is_empty() {
        lines.put("  Add --wait to let them finish first.");
    }
    if let Some(backup) = &manifest.backup {
        lines.spaced(backup.clone());
    }
    if let Some(unbacked) = &manifest.unbacked {
        lines.spaced(unbacked.said.clone());
        lines.extend(maybe_left(&unbacked.unseen));
        lines.put(format!(
            "  to go on without a backup: lemonfiber uninstall {} --without-backup {}",
            manifest.tier.name(),
            manifest.agreement
        ));
    }
    if let Some(backups) = &manifest.backups {
        lines.extend(staying(backups));
    }
    lines
}

/// What is true of containers that may be left, what removes them, and each file left in the
/// place of a service's directory.
pub(super) fn maybe_left(unseen: &Unseen) -> Lines {
    let mut lines = Lines::default();
    lines.spaced(unseen.said.clone());
    lines.put(format!("  {}", unseen.clean_up));
    if !unseen.in_place.is_empty() {
        lines.spaced(
            "Until then these files stay, so that Docker gives no service an empty directory in \
             their place. The next lemonfiber command that changes something takes them away:",
        );
        for at in &unseen.in_place {
            lines.put(format!("  {at}"));
        }
    }
    lines
}

/// That the backups are all that is left, where they are.
pub(super) fn only(left: &Backups) -> String {
    format!(
        "Only your backups are left of what lemonfiber keeps on this machine, in {}: {} \
         archive{}, {}.",
        left.at,
        left.archives,
        s(left.archives),
        humanize(left.bytes)
    )
}

/// The backups that stay, what they hold, how one is put back and how they are removed.
fn staying(backups: &Backups) -> Lines {
    let mut lines = Lines::default();
    lines.spaced(format!(
        "Your backups stay in {}: {} archive{}, {}. They hold credentials, so keep them as \
         private as those.",
        backups.at,
        backups.archives,
        s(backups.archives),
        humanize(backups.bytes)
    ));
    if let Some(command) = &backups.puts_back {
        lines.put(format!(
            "  to put this machine back on a new install: {command}"
        ));
        lines.put(format!(
            "  that one is the newest{}",
            dated(backups.newest_made)
        ));
    }
    for one in &backups.marked {
        lines.put(format!(
            "  stays for sure when a new install prunes its own: {}{}",
            one.name,
            dated(one.made)
        ));
    }
    lines.put(format!("  to remove them for good: {}", backups.by_hand));
    lines
}

/// When an archive was made, as the end of a sentence about it, or nothing where nobody knows.
fn dated(made: Option<Instant>) -> String {
    made.and_then(Instant::calendar)
        .map(|made| format!(", made {made} UTC"))
        .unwrap_or_default()
}

/// What this reading could not read, so a short list says why it is short.
fn unread(manifest: &Manifest) -> Lines {
    let mut lines = Lines::default();
    if manifest.confidence.complete {
        return lines;
    }
    lines.spaced("This reading is incomplete:");
    for why in &manifest.confidence.unread {
        lines.put(format!("  · {why}"));
    }
    lines
}

/// What an uninstall leaves behind, and how to remove each of them.
fn outside(manifest: &Manifest) -> Lines {
    let mut lines = Lines::default();
    if manifest.outside.is_empty() {
        return lines;
    }
    lines.spaced("Not lemonfiber's to remove, and left on this machine:");
    for entry in &manifest.outside {
        lines.put(format!(
            "  {}{}",
            entry.what,
            if entry.found { " — found here" } else { "" }
        ));
        lines.put(format!("      {}", entry.why));
        lines.put(format!("      to remove: {}", entry.by_hand));
    }
    lines
}

/// What became of the removal, where one was asked for, over a machine that keeps `jobs` and
/// whose containers were `unseen`.
fn became(removal: &Removal, jobs: &[&str], unseen: bool) -> Lines {
    let mut lines = Lines::default();
    match removal {
        Removal::Surveyed => {
            lines.spaced("Nothing was removed. Add --confirm to carry this out.");
        }
        Removal::Confirmed => {
            lines.spaced("Agreed to, and nothing was removed: this was a rehearsal.");
        }
        Removal::Complete {
            gone,
            credentials,
            not_backed_up,
            backups,
        } => {
            lines.extend(went(gone, credentials, jobs));
            lines.extend(unkept(*not_backed_up, unseen));
            if let Some(left) = backups {
                lines.extend(staying(left));
            }
            lines.spaced(if gone.is_empty() {
                "There was nothing else of lemonfiber's to remove."
            } else {
                "Everything listed as going is gone."
            });
        }
        Removal::Partial {
            gone,
            credentials,
            not_backed_up,
            backups,
            left,
        } => {
            lines.extend(went(gone, credentials, jobs));
            lines.extend(unkept(*not_backed_up, unseen));
            if let Some(left) = backups {
                lines.extend(staying(left));
            }
            lines.spaced("These could not be removed:");
            for one in left {
                lines.put(format!("  {}", called(&one.name, jobs)));
                lines.put(format!("      {}", one.why));
                lines.put(format!("      to finish: {}", one.by_hand));
            }
        }
    }
    lines
}

/// That no backup was made, where none was: on a yes to that where the containers were
/// `unseen`, and otherwise for want of anything to copy.
fn unkept(not_backed_up: bool, unseen: bool) -> Lines {
    let mut lines = Lines::default();
    if not_backed_up {
        lines.spaced(if unseen {
            "No backup was made: Docker did not answer, and you agreed to go on without one."
        } else {
            "No backup was made: no file of the configuration was there to copy."
        });
    }
    lines
}

/// `name` as it is read on its own: one of `jobs` is said to be a job.
fn called(name: &str, jobs: &[&str]) -> String {
    if jobs.contains(&name) {
        format!("the job {name}")
    } else {
        name.to_owned()
    }
}

/// What went, and the credentials that went with it.
fn went(gone: &[String], credentials: &[String], jobs: &[&str]) -> Lines {
    let mut lines = Lines::default();
    if !gone.is_empty() {
        lines.spaced("Removed:");
        for one in gone {
            lines.put(format!("  {}", called(one, jobs)));
        }
    }
    if !credentials.is_empty() {
        lines.spaced("Credentials destroyed — these are no longer on this machine:");
        for one in credentials {
            lines.put(format!("  {one}"));
        }
    }
    lines
}
