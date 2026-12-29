//! What a rehearsal of a choice about how the media is held comes to: how good it is, the
//! format music takes, and the subtitles beside it.

use super::{reads, reports, Asked};
use crate::app::{Command, SubtitlesAction};
use crate::model::kind;

/// What a rehearsal of `command`, one of the choices about how the media is held, reports.
pub(super) const fn held(command: &Command) -> Asked {
    match command {
        Command::QualityMusic { .. } => reports("quality music", &[kind::MUSIC]),
        Command::Subtitles(SubtitlesAction::Languages) => reads("subtitles languages"),
        Command::Subtitles(_) => reports("subtitles", &[kind::SUBTITLES]),
        _ => reports("quality", &[kind::QUALITY]),
    }
}
