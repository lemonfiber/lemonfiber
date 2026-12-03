//! The subtitle finder, as `lemonfiber subtitles` says it.

use lemonfiber_core::model::{
    FetchOutcome, ItemFetched, ProofState, SubtitleProviderRead, SubtitlesReport, SubtitlesState,
};
use lemonfiber_core::ports::service::{MissingSubtitles, SubtitleProviderState, SubtitledItem};

use crate::render::news::moment;
use crate::render::Lines;

#[cfg(test)]
mod tests;

/// Where the finder stands and why, the language profile, each provider, each item missing
/// a wanted language, and what each fetch asked for came to.
pub(super) fn subtitles(report: &SubtitlesReport) -> Lines {
    let mut lines = Lines::default();
    let rehearsed = if report.rehearsed { " (rehearsal)" } else { "" };
    match &report.finder {
        Some(finder) => lines.put(format!(
            "Subtitles by {finder}: {}{rehearsed}",
            standing(report.state)
        )),
        None => lines.put(format!("Subtitles: {}{rehearsed}", standing(report.state))),
    }
    let proof = &report.proof;
    lines.put(format!(
        "  proof: {}, against {}",
        proved(proof.state),
        proof.against
    ));
    match proof.checked {
        Some(at) => lines.put(format!("  last checked {}", moment(at))),
        None => lines.put("  never checked yet"),
    }
    if let Some(why) = &proof.why {
        lines.put(format!("  {why}"));
    }
    if report.languages.is_empty() {
        lines.put("  languages: none set");
    } else {
        lines.put(format!("  languages: {}", report.languages.join(", ")));
    }
    for provider in &report.providers {
        lines.put(offered(provider));
    }
    for lacking in &report.missing {
        lines.put(missing(lacking));
    }
    for fetched in &report.fetched {
        lines.put(fetch(fetched));
    }
    lines
}

/// Where a finder in `state` stands, in words.
const fn standing(state: SubtitlesState) -> &'static str {
    match state {
        SubtitlesState::Unconfigured => "not set up",
        SubtitlesState::NoProfile => "no language profile set",
        SubtitlesState::Unproven => "not proved yet",
        SubtitlesState::Ready => "ready",
        SubtitlesState::Fetching => "fetching",
        SubtitlesState::Complete => "complete",
        SubtitlesState::Degraded => "degraded",
    }
}

/// What a proof came to, in words.
const fn proved(state: ProofState) -> &'static str {
    match state {
        ProofState::Working => "working",
        ProofState::Unproven => "not proved yet",
        ProofState::Unknown => "cannot be told",
    }
}

/// One provider's line: its name, whether it is in use, where it stands and what it needs.
fn offered(provider: &SubtitleProviderRead) -> String {
    let used = if provider.in_use {
        "in use"
    } else {
        "not in use"
    };
    let needs = match (provider.paid, provider.account) {
        (true, _) => ", needs a paid tier",
        (false, true) => ", needs an account",
        (false, false) => "",
    };
    format!(
        "  provider {}: {used}, {}{needs}",
        provider.name,
        provider_state(&provider.state)
    )
}

/// Where a provider stands, in words.
fn provider_state(state: &SubtitleProviderState) -> String {
    match state {
        SubtitleProviderState::Working => "working".to_owned(),
        SubtitleProviderState::RateLimited { until } => {
            let at = u64::try_from(*until).unwrap_or_default();
            format!("rate-limited until {}", moment(at))
        }
        SubtitleProviderState::Unavailable { why } => format!("unavailable: {why}"),
        SubtitleProviderState::Refused { why } => format!("refused: {why}"),
        SubtitleProviderState::Off => "off".to_owned(),
    }
}

/// One item missing a wanted language.
fn missing(lacking: &MissingSubtitles) -> String {
    format!(
        "  missing {}: {}",
        item(lacking.item),
        lacking.languages.join(", ")
    )
}

/// What a fetch for one item came to.
fn fetch(fetched: &ItemFetched) -> String {
    let named = item(fetched.item);
    match &fetched.outcome {
        FetchOutcome::Fetched { placed, unfound } => {
            let mut said: Vec<String> = placed
                .iter()
                .map(|one| {
                    format!(
                        "placed {} from {} at {}",
                        one.language, one.provider, one.file
                    )
                })
                .collect();
            said.extend(
                unfound
                    .iter()
                    .map(|one| format!("found no {}: {}", one.language, one.why)),
            );
            if said.is_empty() {
                format!("  fetched {named}: nothing placed")
            } else {
                format!("  fetched {named}: {}", said.join("; "))
            }
        }
        FetchOutcome::Rehearsed => format!("  would fetch {named}"),
        FetchOutcome::Unanswered { why } => format!("  did not fetch {named}: {why}"),
    }
}

/// An item, by its media type and the curator's own id for it.
fn item(item: SubtitledItem) -> String {
    format!("{} item {}", item.which.media_type(), item.id)
}
