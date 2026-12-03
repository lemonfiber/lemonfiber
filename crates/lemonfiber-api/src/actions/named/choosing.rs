//! The acts about how the media is held: the quality choice, and the subtitles beside it.
//!
//! Apart from the table that names them for the reason the household's requests and the
//! line's are: six rows reading four fields between them, where a preset that is
//! missing is the only thing any of them can refuse — and the table they came out of is
//! read by every other action on the surface.

use lemonfiber_core::app::{Command, QualityAction, SubtitlesAction};

use super::{Arguments, Refused};
use crate::actions::reading::quality;

/// Every act about how the media is held.
const ABOUT: [&str; 6] = [
    "quality-set",
    "quality-reapply",
    "quality-sync",
    "quality-upgrade",
    "subtitles-fetch",
    "subtitles-prove",
];

/// Whether this action is about how the media is held.
pub(super) fn about_how_media_is_held(action: &str) -> bool {
    ABOUT.contains(&action)
}

/// What the action asks the core for, or why it asks nothing.
///
/// # Errors
///
/// Where a preset is asked for and none was named.
pub(super) fn asked_for(action: &str, given: &Arguments) -> Result<Command, Refused> {
    match action {
        "quality-reapply" => Ok(Command::Quality(QualityAction::Reapply)),
        "quality-sync" => Ok(Command::Quality(QualityAction::Sync)),
        "quality-upgrade" => Ok(Command::QualityUpgrade {
            confirm: given.confirm,
        }),
        "subtitles-fetch" => Ok(Command::Subtitles(SubtitlesAction::Fetch {
            item: given.subtitled,
        })),
        "subtitles-prove" => Ok(Command::Subtitles(SubtitlesAction::Prove)),
        _ => match &given.preset {
            Some(preset) => quality(preset, given.media_type.clone(), given.confirm),
            None => Err(Refused::Missing {
                action: action.to_owned(),
                argument: "preset".to_owned(),
            }),
        },
    }
}
