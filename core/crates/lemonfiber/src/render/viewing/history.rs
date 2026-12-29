//! A member's own viewing history, as it reads in words.

use lemonfiber_core::model::{Completion, HistoryState, ViewingHistoryReport, WatchedPlay};

use crate::render::Lines;

/// A member's own viewing history: what they watched, newest first, or why none is said.
pub(super) fn viewing_history(report: &ViewingHistoryReport) -> Lines {
    let mut lines = Lines::default();
    match report.state {
        HistoryState::Off => lines.put("Viewing history is off, so none is kept."),
        HistoryState::Hidden => lines.put("Viewing history is hidden."),
        HistoryState::Kept => {
            if let Some(begins) = report.begins {
                lines.put(format!("The history begins {}.", begins.said()));
            }
            if report.plays.is_empty() {
                lines.put("Nothing watched yet.");
            }
            for play in &report.plays {
                lines.put(watched(play));
            }
        }
    }
    lines
}

/// One thing watched, when, and how far through.
fn watched(play: &WatchedPlay) -> String {
    let title = match (&play.series, play.episode) {
        (Some(series), Some(episode)) => format!(
            "{series} S{:02}E{:02} {}",
            episode.season, episode.number, play.title
        ),
        (Some(series), None) => format!("{series}: {}", play.title),
        _ => play.title.clone(),
    };
    let through = match play.completion {
        Completion::Finished => "finished".to_owned(),
        Completion::Partly { percent } => format!("{percent}% through"),
        Completion::Unknown => "how far is not known".to_owned(),
    };
    format!("{title}, {}, {through}", play.watched.said())
}
