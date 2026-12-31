//! The acts about how the media is held: the quality choice, and the subtitles beside it.
//!
//! Apart from the table that names them for the reason the household's requests and the
//! line's are: six rows reading four fields between them, refusing only a preset that is
//! missing or names nothing and a subtitle fetch's item named in half or as a media type
//! that is neither `tv` nor `movies` — and the table they came out of is read by every
//! other action on the surface.

use lemonfiber_core::app::{Command, QualityAction, SubtitlesAction};
use lemonfiber_core::ports::media::Kind;
use lemonfiber_core::ports::service::SubtitledItem;
use lemonfiber_ports::media::offered;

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

/// The one item a subtitle fetch is for: none where neither its media type nor its id is
/// given.
///
/// # Errors
///
/// Where one of the two is given without the other, or the media type names neither `tv`
/// nor `movies`.
fn subtitled(action: &str, given: &Arguments) -> Result<Option<SubtitledItem>, Refused> {
    let missing = |argument: &str| Refused::Missing {
        action: action.to_owned(),
        argument: argument.to_owned(),
    };
    match (given.media_type.as_deref(), given.item_id.clone()) {
        (None, None) => Ok(None),
        (Some(_), None) => Err(missing("item_id")),
        (None, Some(_)) => Err(missing("media_type")),
        (Some(named), Some(id)) => Kind::for_media_type(named)
            .map(|which| {
                Some(SubtitledItem {
                    which,
                    id,
                    episode: None,
                })
            })
            .ok_or_else(|| Refused::Unrecognised {
                argument: "media_type".to_owned(),
                offered: format!("try {}", offered(&Kind::ALL.map(Kind::media_type))),
            }),
    }
}

/// What the action asks the core for, or why it asks nothing.
///
/// # Errors
///
/// Where a preset is asked for and none was named, and where the one item a subtitle
/// fetch is for is not named whole.
pub(super) fn asked_for(action: &str, given: &Arguments) -> Result<Command, Refused> {
    match action {
        "quality-reapply" => Ok(Command::Quality(QualityAction::Reapply)),
        "quality-sync" => Ok(Command::Quality(QualityAction::Sync)),
        "quality-upgrade" => Ok(Command::QualityUpgrade {
            confirm: given.confirm,
        }),
        "subtitles-fetch" => Ok(Command::Subtitles(SubtitlesAction::Fetch {
            item: subtitled(action, given)?,
        })),
        "subtitles-prove" => Ok(Command::Subtitles(SubtitlesAction::Prove)),
        _ => match &given.preset {
            Some(preset) => {
                let offer = super::filled(given.offer.clone());
                quality(preset, given.media_type.clone(), offer)
            }
            None => Err(Refused::Missing {
                action: action.to_owned(),
                argument: "preset".to_owned(),
            }),
        },
    }
}
