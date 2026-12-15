//! What a rehearsal of what a member asks to watch, or of a device let in, comes to.

use super::{reports, Asked};
use crate::app::Viewing;
use crate::model::kind;

/// What a member's viewing asks, each reporting what it would come to.
pub(super) const fn viewed(viewing: &Viewing) -> Asked {
    match viewing {
        Viewing::Title { .. } => reports("title", &[kind::TITLE]),
        Viewing::PartWay { .. } => reports("part-way", &[kind::PART_WAY]),
        Viewing::Grant { .. } => reports("grant", &[kind::GRANT]),
        Viewing::Watched { .. } => reports("watched", &[kind::WATCHED]),
        Viewing::Channels { .. } => reports("channels", &[kind::CHANNELS]),
        Viewing::Guide { .. } => reports("guide", &[kind::GUIDE]),
        Viewing::Tune { .. } => reports("tune", &[kind::TUNED]),
        Viewing::Play { .. } => reports("play", &[kind::PLAY]),
        Viewing::FlagSubtitle { .. } => reports("subtitle-flag", &[kind::SUBTITLE_FLAG]),
        Viewing::ApproveDevice { .. } => reports("device-approve", &[kind::APPROVAL]),
        Viewing::Spoke { .. } => reports("spoke", &[kind::RENEWED]),
    }
}
