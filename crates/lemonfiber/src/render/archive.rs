//! What a capture, a restore and a support bundle tell the operator they did.
//!
//! The three answers about an archive, together because they share the sentence
//! that names what one covers and because all three end by telling somebody what
//! is now on their disk and how careful to be with it. The listing of what has been
//! kept is here for the same reason: it is what a restore is asked with, and it
//! ends by saying how to ask.
//!
//! A restore's listing and what a restore did are one answer with the listing
//! always in it, and only one of the two is worth reading at a time: before, the
//! listing is the whole point and there is nothing else to say; after, repeating it
//! would put the same paragraph on the screen twice in one run.

use std::path::Path;

use lemonfiber_core::app::archives::Listing;
use lemonfiber_core::app::restore::{Preview, Report as Restored, Restoration};
use lemonfiber_core::app::support::Bundle;
use lemonfiber_core::app::Outcome;
use lemonfiber_core::backup::run::{Named, Report as Capture};
use lemonfiber_core::backup::{Crossing, Scope};
use lemonfiber_core::copying::Copied;
use lemonfiber_words::bytes::humanize;
use lemonfiber_words::text::plain;

use super::Lines;

/// A backup taken, a support bundle gathered or the archives kept, each as its own lines.
pub(super) fn shown(outcome: &Outcome) -> Lines {
    match outcome {
        Outcome::Backup(report) => backup(report),
        Outcome::Bundle(report) => bundle(report),
        Outcome::Archives(listing) => kept(listing),
        _ => Lines::default(),
    }
}

/// Where a backup went, and how private it is — or where one would go.
///
/// One rendering in two tenses rather than two renderings, because a capture is
/// settled before it is written: the destination, what it would hold, how large it is
/// and which older archives retention has no room for are all worked out before the
/// archive exists. Only the verbs move.
pub(crate) fn backup(report: &Capture) -> Lines {
    let mut lines = Lines::default();
    lines.put(format!(
        "{} {} to {}",
        if report.rehearsed {
            "Would back up"
        } else {
            "Backed up"
        },
        scope_name(&report.scope),
        report.path.display()
    ));
    if report.sensitive {
        lines.put(
            "This backup contains credentials — the VPN key, provider passwords and API keys. \
             Keep it as private as the secrets inside it.",
        );
    }
    if !report.missing.is_empty() {
        lines.put(format!(
            "Not in it, because no file was there to copy: {}.",
            report.missing.join(", ")
        ));
    }
    lines.extend(not_kept(report));
    if !report.pruned.is_empty() {
        lines.put(format!(
            "{} {} older backup(s): {}.",
            if report.rehearsed {
                "Would prune"
            } else {
                "Pruned"
            },
            report.pruned.len(),
            report.pruned.join(", ")
        ));
    }
    // Said only where there is something to say. A capture inside the budget is done
    // while somebody is still reading the line above it, and announcing that on every
    // backup anybody ever takes would be noise. A capture past it is the one an
    // operator wonders about afterwards, and the answer is its size.
    if !report.pace.brisk {
        lines.put(format!(
            "This moved {} — past the {} a capture is reckoned to manage in a minute, so a \
             wait here is the size of what you keep rather than a fault.",
            humanize(report.pace.moved),
            humanize(report.pace.budget)
        ));
    }
    if report.rehearsed {
        lines.spaced("Nothing has been written. Run it without --dry-run to take the backup.");
    }
    lines
}

/// What of the services' files the backup does not hold, or not wholly.
fn not_kept(report: &Capture) -> Lines {
    let mut lines = Lines::default();
    let named = |files: &[Named]| -> Vec<String> {
        files
            .iter()
            .flat_map(|one| &one.paths)
            .map(|path| path.display().to_string())
            .collect()
    };
    let (left_out, listed) = (named(&report.left_out), named(&report.access_lists.found));
    if !left_out.is_empty() {
        lines.put(format!(
            "Not in it, because these are links, sockets or the like and no plain files, or have a \
             name a restore uses for its own: {}.",
            left_out.join(", ")
        ));
    }
    if !listed.is_empty() {
        lines.put(format!(
            "These have an access list, which a backup does not keep, so once restored their \
             group may have more rights than now: {}.",
            listed.join(", ")
        ));
    }
    if !report.access_lists.unseen.is_empty() {
        lines.put(format!(
            "You may not look into a directory of {}, so files there may have an access list \
             that is not named here.",
            report.access_lists.unseen.join(", ")
        ));
    }
    lines
}

/// Which backups this machine has kept, and how to put one back.
///
/// The names and nothing else, because a name is what a restore is asked for and
/// what an archive holds is the answer to naming one. Newest first, since the
/// archive most often wanted is the one taken last.
pub(crate) fn kept(listing: &Listing) -> Lines {
    let mut lines = Lines::default();
    if listing.archives.is_empty() {
        lines.put("No backups have been taken on this machine yet.");
        lines.spaced("Take one with:  lemonfiber backup");
        return lines;
    }
    lines.put("Backups kept on this machine, newest first:");
    for name in &listing.archives {
        lines.put(format!("  {name}"));
        let refused = listing.not_restorable.iter().find(|one| one.name == *name);
        if let Some(refused) = refused {
            lines.put(format!(
                "    not one this lemonfiber can put back: {}",
                refused.why
            ));
        }
    }
    lines.spaced("Put one back with:  lemonfiber restore <archive>");
    lines
}

/// What a restore did not put back as it was, and what it leaves beside what it put back.
fn beside(done: &Restored) -> Lines {
    let mut lines = Lines::default();
    let raised: Vec<String> = done
        .raised
        .iter()
        .flat_map(|one| &one.paths)
        .map(|path| path.display().to_string())
        .collect();
    if !raised.is_empty() {
        lines.put(format!(
            "These ran with the rights of the user or group that owns them, which no backup \
             gives back: {}.",
            raised.join(", ")
        ));
    }
    for one in &done.earlier {
        let size = one
            .bytes
            .map(|bytes| format!(" It takes {}.", humanize(bytes)))
            .unwrap_or_default();
        lines.put(format!(
            "An earlier restore was cut off, and what it had replaced is kept in {}.{size} \
             Delete it once you are sure you do not need it.",
            one.at.display()
        ));
    }
    if !done.undeleted.is_empty() {
        let left: Vec<String> = done
            .undeleted
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        lines.put(format!(
            "Replaced and no longer needed, and could not be deleted, which the next restore \
             tries again: {}.",
            left.join(", ")
        ));
    }
    lines
}

/// What a restore would overwrite, or what it put back.
pub(crate) fn restoration(report: &Restoration) -> Lines {
    match &report.done {
        None => {
            let mut lines = would(&report.would);
            lines.extend(located(report));
            lines
        }
        Some(done) => {
            let mut lines = Lines::default();
            lines.put(format!(
                "Restored {} from a backup taken by lemonfiber {}.",
                scope_name(&done.scope),
                done.from_version
            ));
            if let Some(relocation) = &done.relocated {
                lines.put(format!(
                    "Re-pointed the data root from {} to {}.",
                    relocation.was, relocation.now
                ));
            }
            lines.extend(super::household_restored::restored(&done.household));
            lines.extend(super::since_restore::leads_back(
                done.kept_first.as_ref(),
                done.nothing_leads_back,
            ));
            lines.extend(keyed(done));
            lines.extend(beside(done));
            for one in &done.set_aside {
                lines.put(format!(
                    "An update of {} was cut off before this restore, so nothing of it is put \
                     back. What it kept is in {}: delete that directory once you are sure you \
                     do not need it.",
                    one.plugin, one.at
                ));
            }
            lines.extend(located(report));
            lines.extend(another_users(done));
            lines.extend(running(done));
            lines.extend(next_steps());
            lines
        }
    }
}

/// Which services cannot use what came back, since it is another user's, and what to type.
fn another_users(done: &Restored) -> Lines {
    let mut lines = Lines::default();
    let theirs: Vec<&str> = done
        .stranded
        .iter()
        .filter(|one| !one.directories.is_empty())
        .map(|one| one.service.as_str())
        .collect();
    if !theirs.is_empty() {
        lines.put(format!(
            "The files of these services came back as another user's than they run as, so they \
             cannot use them: {}. Before you bring the stack up, type:",
            theirs.join(", ")
        ));
        for typed in &done.give_back {
            lines.put(format!("  {typed}"));
        }
    }
    let unread: Vec<&str> = done
        .stranded
        .iter()
        .flat_map(|one| &one.unread)
        .map(String::as_str)
        .collect();
    if !unread.is_empty() {
        lines.put(format!(
            "Who owns these could not be read, so whether their services can use them is not \
             known: {}. Once the stack is up, lemonfiber doctor --only storage looks again.",
            unread.join(", ")
        ));
    }
    lines
}

/// What is said of files of another release than the one that is to read them.
fn crossed(crossing: &Crossing) -> String {
    match (&crossing.was, &crossing.now) {
        (Some(was), Some(now)) if crossing.is_older => format!(
            "Its files are of release {was}, and {now} is to read them: it may convert them when \
             it starts, after which {was} may not read them any more."
        ),
        (Some(was), Some(now)) => format!(
            "Its files are of release {was}, and {now} is to read them. Which of the two is the \
             later is not known."
        ),
        _ => {
            "Which release its files are of is not known, so neither is whether the one that runs \
              here can read them."
                .to_owned()
        }
    }
}

/// What became of lemonfiber's own commands that ran while its settings were put back.
fn running(done: &Restored) -> Lines {
    let mut lines = Lines::default();
    if !done.restarted.is_empty() {
        lines.put(format!(
            "Started again, so they go by what was put back: {}.",
            done.restarted.join(", ")
        ));
    }
    for one in &done.outdated {
        if one.name == "ui" {
            lines.put(format!(
                "A web console that is running goes on with the settings and the certificate it \
                 started with: stop it and run {} again.",
                one.command
            ));
            continue;
        }
        let why = one
            .why
            .as_ref()
            .map(|why| format!(" ({})", plain(why)))
            .unwrap_or_default();
        lines.put(format!(
            "{} runs on with the settings it started with{why}. Start it again: {}",
            one.name, one.command
        ));
    }
    lines
}

/// What a restore did with the keys the backup held.
fn keyed(done: &Restored) -> Lines {
    let mut lines = Lines::default();
    for settled in &done.core_keys {
        lines.extend(super::credentials::reaching::settled(settled));
    }
    if let Some(why) = &done.core_keys_unread {
        lines.put(format!(
            "Which services were left without a key lemonfiber answers to cannot all be told: {}",
            plain(why)
        ));
    }
    if !done.claims_revoked.is_empty() {
        lines.put(format!(
            "The backup held claims nobody had collected, which were revoked since they may have \
             been collected after it: {}. Mint a new claim for each program that still needs a \
             key.",
            plain(&done.claims_revoked.join(", "))
        ));
    }
    if !done.keys_again.is_empty() {
        lines.put(
            "These keys work again. This machine kept no record of them, so whether you revoked \
             one since the backup cannot be told:",
        );
        for key in &done.keys_again {
            lines.put(format!(
                "  {}; {} revokes it",
                plain(&key.name),
                plain(&key.revoke)
            ));
        }
    }
    lines
}

/// The data location the restored settings name, with what to do where it is not there.
fn located(report: &Restoration) -> Lines {
    let mut lines = Lines::default();
    if let Some(location) = &report.data_location {
        lines.put(if location.there {
            format!("The data location is {}, which is there.", location.path)
        } else {
            format!(
                "The data location is {}, which is not there. Connect the drive it is on, or \
                 name where it is now: lemonfiber config set DATA_ROOT <path>",
                location.path
            )
        });
    }
    lines
}

/// The archive's own account of itself, read before anything is overwritten.
fn would(preview: &Preview) -> Lines {
    let mut lines = Lines::default();
    lines.put(format!(
        "This backup holds {}, taken by lemonfiber {} on {}.",
        scope_name(&preview.manifest.scope),
        preview.manifest.product_version,
        preview.manifest.created_at.said(),
    ));
    for member in &preview.manifest.members {
        lines.put(format!("  - {}", member.label));
    }
    if preview.downgrade {
        lines.put(
            "It is from an older major version; restoring it is allowed but may need a further \
             reconcile.",
        );
    }
    if let Some(crossing) = &preview.crossing {
        lines.put(crossed(crossing));
    }
    lines.extend(super::since_restore::foretold(
        preview.keeps_first.as_ref(),
        preview.unbacked.as_ref(),
    ));
    lines.extend(super::household_restored::foretold(
        preview.household.as_ref(),
    ));
    lines.extend(super::withheld::returning(
        &preview.returns,
        &preview.manifest.created_at.said(),
    ));
    if let Some(relocation) = &preview.relocation {
        lines.put(format!(
            "It was taken against a different data root ({} → {}); re-run with --repoint to \
             restore onto this machine's.",
            relocation.was, relocation.now
        ));
    }
    lines
}

/// What a bundle would hold, or where the one that exists went.
pub(crate) fn bundle(report: &Bundle) -> Lines {
    match &report.path {
        None => described(report),
        Some(path) => written(report, path),
    }
}

/// What a bundle would hold, while there is still nothing to attach.
///
/// The size is stated here rather than after writing, which is the whole reason a bare run
/// writes nothing: an operator decides whether to make this file at the one moment the
/// answer can still change what they do.
fn described(report: &Bundle) -> Lines {
    let contents = &report.contents;
    let mut lines = Lines::default();
    lines.put("A support bundle would hold:");
    for (name, _) in contents.files() {
        lines.put(format!("  {name}"));
    }
    lines.spaced(format!("{} in all.", humanize(report.bytes)));
    // Named rather than passed over, and set apart rather than mixed into the listing: a
    // gap nobody mentions reads as an absence of trouble instead of an absence of
    // information, and one buried among the filenames reads as neither.
    if !contents.missing.is_empty() {
        lines.spaced("Could not be read:");
        for gap in &contents.missing {
            lines.put(format!("  {gap}"));
        }
    }
    if !contents.terms.revealed.is_empty() {
        let (subject, verb) = if contents.terms.revealed.len() == 1 {
            ("it", "is")
        } else {
            ("they", "are")
        };
        lines.spaced(format!(
            "It will hold {} as {subject} {verb}, because you asked, and will say so on its first page.",
            contents.terms.revealed.join(", "),
        ));
    }
    // Where it would land, said with the sentence that says it has not been written.
    // A description of what would be in the file and not of where the file would be is
    // half an answer: an operator deciding at a shell wants to know what they would
    // then have to go and find.
    if let Some(at) = &report.would_go {
        lines.spaced(format!("It would be written to {}.", at.display()));
    }
    lines.spaced(contents.terms.unreplaced.as_str());
    lines.spaced("Nothing has been written. Run `lemonfiber support --write` to produce it.");
    lines
}

/// Where a bundle went, how large it is, and what a reader will find in it.
fn written(report: &Bundle, path: &Path) -> Lines {
    let mut lines = Lines::default();
    lines.put(format!(
        "Written to {} ({})",
        path.display(),
        humanize(report.bytes)
    ));
    for (name, _) in report.contents.files() {
        lines.put(format!("  {name}"));
    }
    lines.spaced(report.contents.terms.unreplaced.as_str());
    lines.spaced("Nothing has left this machine. You send it yourself.");
    lines
}

/// How a scope reads in a line of output.
pub(super) fn scope_name(scope: &Scope) -> String {
    copied_name(&Copied::from(scope.clone()))
}

/// What a copy copies, as a sentence names it.
pub(super) fn copied_name(copied: &Copied) -> String {
    match copied {
        Copied::WholeStack => "the whole stack".to_owned(),
        Copied::Service { name } => format!("service {name}"),
        // Named by the setup rather than by the trees, because the trees are listed
        // underneath it and the project is what the operator recognises it by.
        Copied::Existing {
            project: Some(project),
            ..
        } => format!("the setup {project}, taken over"),
        Copied::Existing { project: None, .. } => "a setup taken over".to_owned(),
    }
}

/// What a restore leaves the operator to do, once the files are back in place.
fn next_steps() -> Lines {
    let mut lines = Lines::default();
    lines.put(
        "Now start the stack:  lemonfiber up <form>. The first start connects the services to each \
         other again and checks that the restored credentials still work.",
    );
    lines
}

#[cfg(test)]
mod tests;
