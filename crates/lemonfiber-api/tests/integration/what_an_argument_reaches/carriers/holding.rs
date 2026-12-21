//! Where each argument a choice about how the media is held takes is carried in the
//! command it reaches.

use lemonfiber_api::actions::Arguments;
use lemonfiber_core::app::{Command, QualityAction, SubtitlesAction};

/// Whether the command has the media type it was given in it: the quality choice's, or
/// the one item a subtitle fetch is for.
pub(super) fn carries_media_type(command: &Command) -> bool {
    matches!(
        command,
        Command::Quality(QualityAction::Set {
            media_type: Some(_),
            ..
        }) | Command::QualityMusic { .. }
            | Command::Subtitles(SubtitlesAction::Fetch { item: Some(_) })
    )
}

pub(super) fn give_media_type(given: &mut Arguments) {
    given.media_type = Some("tv".to_owned());
}

/// Whether the command has the one item a subtitle fetch is for in it, by the id given.
pub(super) fn carries_item_id(command: &Command) -> bool {
    matches!(
        command,
        Command::Subtitles(SubtitlesAction::Fetch { item: Some(item) }) if item.id == lemonfiber_core::ports::service::CuratorId::from(ITEM_ID)
    )
}

/// The curator's id given, apart from what an action is handed by default.
const ITEM_ID: i64 = 41;

pub(super) fn give_item_id(given: &mut Arguments) {
    given.item_id = Some(lemonfiber_core::ports::service::CuratorId::from(ITEM_ID));
}
