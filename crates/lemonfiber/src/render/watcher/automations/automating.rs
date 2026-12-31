//! Cross-seeding and announce-driven grabbing, as `lemonfiber cross-seed` and
//! `lemonfiber announce` say them.

use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{
    AnnounceFiltered, AnnounceReport, AnnounceState, ClientStanding, CrossSeedReport,
    CrossSeedState, FilterKept, FilterLeaving, FilterRead, OriginalState, Reloaded, Replayed,
    Searched,
};
use lemonfiber_core::ports::service::{
    AnnounceChannel, AnnounceChannelState, CredentialTaken, HeldBecause, IndexerAnswered,
    MatchDecision,
};

use super::proved_by;
use crate::render::news::moment;
use crate::render::Lines;

/// What an automation's proof is called where its lines say it.
const PROOF: &str = "Its proof";

/// Cross-seeding: where it stands, its proof, the last pass and what it decided, and the
/// credentials.
pub(super) fn cross_seed(report: &CrossSeedReport) -> Lines {
    let mut lines = Lines::default();
    if report.rehearsed {
        lines.put("Rehearsal: a pass asked adds nothing.");
    }
    match &report.searched {
        Some(Searched::Started) => lines.put("A pass started."),
        Some(Searched::Busy) => lines.put("A pass is already running, so none started."),
        Some(Searched::Unanswered { why }) => lines.put(format!("No pass started: {why}")),
        None => {}
    }
    if report.testing {
        lines.put("Another test is running, so this one did not run: the proof below is the last one kept.");
    }
    lines.put(format!(
        "Cross-seeding by {} is {}.",
        report.tool,
        crossing(report.state)
    ));
    proved_by(&mut lines, PROOF, &report.proof);
    unread(&mut lines, &report.unread);
    match &report.client {
        ClientStanding::Accepted => lines.put("The torrent client takes its credential."),
        ClientStanding::Halted { why } => lines.put(format!("Additions are halted: {why}")),
    }
    for indexer in &report.indexers {
        if let CredentialTaken::Refused { why } = &indexer.credential {
            lines.put(format!(
                "The indexer {} refuses its credential: {why}",
                indexer.name
            ));
        }
    }
    if let Some(pass) = &report.pass {
        let rehearsal = if pass.dry_run { "a dry run, " } else { "" };
        match pass.ended {
            Some(ended) => lines.put(format!(
                "The last pass, {rehearsal}ran from {} to {}.",
                at(pass.started),
                at(ended)
            )),
            None => lines.put(format!(
                "A pass, {rehearsal}running since {}.",
                at(pass.started)
            )),
        }
        for indexer in &pass.indexers {
            if let IndexerAnswered::Failed { why } = &indexer.answered {
                lines.put(format!("  {} failed: {why}", indexer.name));
            }
        }
    }
    for item in &report.items {
        lines.put(item.item.clone());
        for one in &item.matches {
            lines.put(format!("  {}: {}", one.tracker, decided(&one.decision)));
        }
    }
    lines
}

/// Announce-driven grabbing: where it stands, its proof, each channel, each filter, each
/// match held and the lines left unparsed.
pub(super) fn announce(report: &AnnounceReport) -> Lines {
    let mut lines = Lines::default();
    match &report.reloaded {
        Some(Reloaded::Loaded { filters }) => {
            lines.put(format!("Filters read again: {filters} loaded."));
        }
        Some(Reloaded::Unanswered { why }) => {
            lines.put(format!("The filters were not read again: {why}"));
        }
        None => {}
    }
    if let Some(replayed) = &report.replayed {
        lines.put(format!(
            "The line replayed, nothing grabbed: {}",
            replay(replayed)
        ));
    }
    if let Some(filtered) = &report.filtered {
        lines.put(changed(filtered, report.rehearsed));
    }
    lines.put(format!(
        "Announce grabbing by {} is {}.",
        report.watcher,
        announcing(report.state)
    ));
    proved_by(&mut lines, PROOF, &report.proof);
    unread(&mut lines, &report.unread);
    for one in &report.channels {
        lines.put(channel(one));
    }
    for read in &report.filters {
        filter(&mut lines, read);
    }
    for one in &report.leaving {
        lines.put(leaving(one));
    }
    for held in &report.held {
        let because = match &held.because {
            HeldBecause::Capped => "its filter holds at its cap".to_owned(),
            HeldBecause::Unanswered { destination, why } => {
                format!("{destination} did not answer: {why}")
            }
        };
        lines.put(format!(
            "Held for {}: {}, {because}",
            held.filter, held.release
        ));
    }
    for destination in &report.destinations {
        if destination.left {
            lines.put(format!(
                "lemonfiber delivers to {} no more and left it there, as somebody may have made it \
                 by hand: remove it in {} if nobody uses it",
                destination.name, report.watcher
            ));
        } else if let CredentialTaken::Refused { why } = &destination.credential {
            lines.put(format!(
                "{} refuses its credential: {why}",
                destination.name
            ));
        }
    }
    if report.unparsed > 0 {
        lines.put(format!("{} lines left unparsed.", report.unparsed));
    }
    lines
}

/// A channel a tracker announces in, and when it last did.
fn channel(channel: &AnnounceChannel) -> String {
    let state = match channel.state {
        AnnounceChannelState::Connected => "connected",
        AnnounceChannelState::Disconnected => "disconnected",
    };
    let last = channel.last_line.map_or_else(
        || "no line yet".to_owned(),
        |when| format!("last line {}", at(when)),
    );
    format!(
        "{} on {} for {}: {state}, {last}",
        channel.name, channel.network, channel.tracker
    )
}

/// A filter as the watcher holds it, and how lemonfiber keeps it where it does.
fn filter(lines: &mut Lines, read: &FilterRead) {
    let filter = &read.filter;
    let mut said = vec![if filter.enabled {
        "enabled"
    } else {
        "disabled"
    }
    .to_owned()];
    if let Some(cap) = filter.cap {
        said.push(format!(
            "{} of {} grabs in {} s",
            filter.grabs, cap.grabs, cap.window
        ));
    }
    if filter.capped {
        said.push("holding at its cap".to_owned());
    }
    if read.silent {
        said.push("silent".to_owned());
    }
    if read.unlimited {
        said.push("no limit".to_owned());
    } else if filter.set.as_ref().is_some_and(|set| !set.exact) {
        said.push("a burst of matches can pass its limit".to_owned());
    }
    lines.put(format!(
        "Filter {} to {}: {}",
        filter.name,
        filter.destination,
        said.join(", ")
    ));
    if let Some(why) = &read.held {
        lines.put(format!("  held: {why}"));
    }
    if let Some(kept) = &read.kept {
        standing(lines, kept);
    }
}

/// How lemonfiber keeps a filter, beneath how the watcher holds it.
fn standing(lines: &mut Lines, kept: &FilterKept) {
    lines.put("  made in lemonfiber: a change in the announce watcher's own screen is overwritten");
    if !kept.handed_over {
        let why = kept
            .why
            .as_ref()
            .map_or_else(String::new, |why| format!(": {why}"));
        lines.put(format!("  the announce watcher does not have it yet{why}"));
    }
    if let Some(when) = kept.put_back {
        lines.put(format!("  put back {}", at(when)));
    }
    if let Some(original) = &kept.original {
        let state = match original.state {
            OriginalState::Off => "which is off",
            OriginalState::Owed => "which is still to be switched off",
            OriginalState::On => "which is on",
            OriginalState::Gone => "which is gone from the announce watcher",
            OriginalState::Unread => "which could not be read",
        };
        lines.put(format!("  made from {}, {state}", original.name));
    }
}

/// What is still to be done in the watcher for a filter lemonfiber no longer keeps.
fn leaving(one: &FilterLeaving) -> String {
    match (&one.original, one.gone) {
        (Some(original), true) => {
            format!(
                "{original}, which {} was made from, is still to be switched on again.",
                one.name
            )
        }
        (Some(original), false) => format!(
            "The announce watcher still holds the removed filter {}. {original}, which it was made \
             from, is switched on again once it is gone.",
            one.name
        ),
        (None, _) => format!(
            "The announce watcher still holds the removed filter {}.",
            one.name
        ),
    }
}

/// Each of `unread`, what could not be read of an automation and why.
fn unread(lines: &mut Lines, unread: &[String]) {
    for one in unread {
        lines.put(format!("Not read: {one}"));
    }
}

/// An instant, as a moment.
fn at(when: Instant) -> String {
    moment(when.seconds())
}

/// What one match was decided as, in words.
fn decided(decision: &MatchDecision) -> String {
    match decision {
        MatchDecision::Added { link, .. } => format!("added, linked at {link}"),
        MatchDecision::WouldAdd => "would add".to_owned(),
        MatchDecision::NearMiss { difference } => format!("a near miss: {difference}"),
        MatchDecision::Partial { missing } => format!("partial, missing {}", missing.join(", ")),
        MatchDecision::Skipped { why } => format!("skipped: {why}"),
        MatchDecision::Refused { source, link } => {
            format!("refused: {source} and {link} are not on one filesystem")
        }
    }
}

/// A replayed line's decision, in words.
fn replay(replayed: &Replayed) -> String {
    match replayed {
        Replayed::Caught { filter } => format!("caught by {filter}"),
        Replayed::Uncaught { filters } => {
            let each: Vec<String> = filters
                .iter()
                .map(|one| format!("{}: {}", one.filter, one.why))
                .collect();
            format!("caught by no filter ({})", each.join("; "))
        }
        Replayed::Unparsed => "the line could not be read".to_owned(),
        Replayed::Unsupported { why } => format!("it cannot decide a line without grabbing: {why}"),
        Replayed::Unanswered { why } => format!("not decided: {why}"),
    }
}

/// What a change to a filter came to, in words, as what it would come to where it was
/// `rehearsed`.
fn changed(filtered: &AnnounceFiltered, rehearsed: bool) -> String {
    let waiting = |handed_over: bool, why: &Option<String>| {
        if handed_over || rehearsed {
            return String::new();
        }
        let why = why
            .as_ref()
            .map_or_else(String::new, |why| format!(": {why}"));
        format!(" The announce watcher does not have the change yet{why}.")
    };
    let everything = |takes_everything: bool| {
        if takes_everything {
            " It takes everything its trackers announce."
        } else {
            ""
        }
    };
    match filtered {
        AnnounceFiltered::Kept {
            takes_everything,
            handed_over,
            why,
            ..
        } => format!(
            "The filter {} kept.{}{}",
            if rehearsed { "would be" } else { "is" },
            everything(*takes_everything),
            waiting(*handed_over, why)
        ),
        AnnounceFiltered::TakesOver {
            original,
            left_behind,
            takes_everything,
        } => format!(
            "The filter {} was made in the announce watcher's own screen. lemonfiber would make \
             a copy that is its own, and switch the original off; it stays in that screen as it \
             is. {left_behind} of its settings do not come along.{} Add --confirm to go ahead.",
            original.name,
            everything(*takes_everything)
        ),
        AnnounceFiltered::Removed {
            name,
            handed_over,
            why,
            ..
        } => format!(
            "The filter {name} {} removed.{}",
            if rehearsed { "would be" } else { "is" },
            waiting(*handed_over, why)
        ),
        AnnounceFiltered::Unconfirmed { name, .. } => {
            format!("The filter {name} is kept. Add --confirm to remove it.")
        }
    }
}

/// Where cross-seeding stands, in words.
const fn crossing(state: CrossSeedState) -> &'static str {
    match state {
        CrossSeedState::Unproven => "not proved yet",
        CrossSeedState::Ready => "ready",
        CrossSeedState::Searching => "searching",
        CrossSeedState::Seeding => "seeding",
        CrossSeedState::Degraded => "degraded",
        CrossSeedState::NoMatch => "finding no match",
    }
}

/// Where announce-driven grabbing stands, in words.
const fn announcing(state: AnnounceState) -> &'static str {
    match state {
        AnnounceState::Unproven => "not proved yet",
        AnnounceState::Ready => "ready",
        AnnounceState::Watching => "watching",
        AnnounceState::Holding => "holding at a cap",
        AnnounceState::Degraded => "degraded",
        AnnounceState::Disconnected => "disconnected",
    }
}

#[cfg(test)]
mod tests;
