//! Library cleanup, as `lemonfiber cleanup` says it.

use lemonfiber_core::model::{
    Cleaned, CleanupCandidate, CleanupHeldBack, CleanupPlan, CleanupReport, CleanupRule,
    CleanupState,
};
use lemonfiber_words::bytes::humanize;

use super::proved_by;
use crate::render::Lines;

/// What cleanup's proof is called where its lines say it.
const PROOF: &str = "Its proof";

/// How many of the titles a plan leaves out for one reason are named.
const NAMED: usize = 5;

/// Library cleanup: where it stands, its proof, the plan drawn last with each candidate and
/// what the last apply came to.
pub(super) fn cleanup(report: &CleanupReport) -> Lines {
    let mut lines = Lines::default();
    if report.rehearsed {
        lines.put("Rehearsal: no plan was kept and nothing was removed.");
    }
    lines.put(format!("Library cleanup is {}.", state(report.state)));
    if report.state == CleanupState::Unconfigured {
        return lines;
    }
    proved_by(&mut lines, PROOF, &report.proof);
    lines.put(format!(
        "A file nobody has played for {} days may be chosen.",
        report.idle_days
    ));
    if let Some(why) = &report.refused {
        lines.put(format!("No plan was drawn: {why}."));
    }
    match &report.plan {
        Some(plan) => planned(&mut lines, plan),
        None if report.nothing_matches => {
            lines.put("Nothing matches, so there is nothing to clean.");
        }
        None => {}
    }
    if let Some(applied) = &report.applied {
        lines.put(format!(
            "The last apply, of plan {}, {}:",
            applied.plan,
            applied.at.said()
        ));
        if applied.files.is_empty() {
            lines.put("  the viewing history was deleted while it ran, so what became of each file is not kept here: `lemonfiber history` names them.");
        }
        for file in &applied.files {
            let why = file
                .why
                .as_deref()
                .map(|why| format!(": {why}"))
                .unwrap_or_default();
            lines.put(format!(
                "  {} {} of {}{why}",
                cleaned(file.came_to),
                file.path,
                file.title
            ));
        }
    }
    lines
}

/// The lines of `plan`: its id, what it reclaims, and each title with each candidate.
fn planned(lines: &mut Lines, plan: &CleanupPlan) {
    lines.put(format!(
        "Plan {} reclaims {}; apply it with `lemonfiber cleanup apply {}`.",
        plan.id,
        humanize(plan.reclaims),
        plan.id
    ));
    for title in &plan.titles {
        lines.put(format!("  {} ({}):", title.title, title.curator));
        for candidate in &title.candidates {
            lines.put(format!("    {}", candidate_line(candidate)));
        }
    }
    if let Some(limit) = &plan.limit {
        lines.put(format!("Mind: {limit}."));
    }
    for held_back in &plan.held_back {
        lines.put(left_out(held_back));
    }
}

/// The titles `held_back` leaves out: how many, why, and the first [`NAMED`] of them.
fn left_out(held_back: &CleanupHeldBack) -> String {
    let named: Vec<&str> = held_back
        .titles
        .iter()
        .take(NAMED)
        .map(String::as_str)
        .collect();
    let more = match held_back.titles.len().saturating_sub(NAMED) {
        0 => String::new(),
        more => format!(" and {more} more, which `lemonfiber cleanup show --json` names"),
    };
    format!(
        "Left out of it are {} titles, because {}: {}{more}.",
        held_back.titles.len(),
        held_back.why,
        named.join(", ")
    )
}

/// One candidate: what it holds, its file and size, the rule and the evidence.
fn candidate_line(candidate: &CleanupCandidate) -> String {
    let held = if candidate.episodes.is_empty() {
        String::new()
    } else {
        let episodes: Vec<String> = candidate
            .episodes
            .iter()
            .map(|episode| format!("S{:02}E{:02}", episode.season, episode.number))
            .collect();
        format!("{} ", episodes.join(", "))
    };
    format!(
        "{held}{} ({}), {}: last played {}, {} finished plays",
        candidate.file.path,
        humanize(candidate.file.size),
        rule(candidate.rule),
        candidate.evidence.last_played.said(),
        candidate.evidence.finished
    )
}

/// Where cleanup stands, in words.
const fn state(state: CleanupState) -> &'static str {
    match state {
        CleanupState::Unconfigured => {
            "not run: this stack records no playback, or no curator files video"
        }
        CleanupState::Idle => "idle",
        CleanupState::DryRun => "rehearsing a plan",
        CleanupState::AwaitingConfirmation => "awaiting confirmation of a plan",
        CleanupState::Cleaning => "applying a plan",
        CleanupState::Degraded => {
            "degraded: what the household watched and asked cannot all be read"
        }
        CleanupState::Held => "held: plans are drawn, none applied",
    }
}

/// The rule that chose a candidate, in words.
const fn rule(rule: CleanupRule) -> &'static str {
    match rule {
        CleanupRule::PlayedAndIdle => "played, idle and wanted by nobody",
    }
}

/// What asking to remove a file came to, in words.
const fn cleaned(cleaned: Cleaned) -> &'static str {
    match cleaned {
        Cleaned::Removed => "removed",
        Cleaned::Kept => "kept",
        Cleaned::AlreadyGone => "already gone",
    }
}
