//! Which commands do nothing but answer, so that their answer is all a script is handed.

use super::Command;
use crate::app::rehearsal::Rehearsal;
use crate::app::update;
use crate::app::{
    AlertAction, AnnounceAction, Automating, BandwidthAsked, CleanupAction, CrossSeedAction,
    MetricsAction, PlaybackStatsAction, QualityAction, Reclaiming, SubtitlesAction, Viewing,
    WatchedAction,
};

impl Command {
    /// Whether it changes nothing in the stack and ends in one answer.
    ///
    /// Under `--json` such an answer is the one document printed. A start, a pull, a stop and
    /// every other act say what they do as they go, each line a document of its own, and so does
    /// a read of the logs.
    #[must_use]
    pub fn only_answers(&self) -> bool {
        match self {
            Self::Logs(_) => false,
            Self::Doctor(_)
            | Self::Trace(_)
            | Self::Household { .. }
            | Self::Held(_)
            | Self::Alerts(AlertAction::Show)
            | Self::Quality(QualityAction::Show | QualityAction::Explain { .. })
            | Self::Subtitles(SubtitlesAction::Show | SubtitlesAction::Languages)
            | Self::Viewing(
                Viewing::Title { .. }
                | Viewing::PartWay { .. }
                | Viewing::Channels { .. }
                | Viewing::Guide { .. },
            )
            | Self::Space(Reclaiming {
                agreement: None, ..
            })
            | Self::Forget { confirm: false, .. }
            | Self::Remove {
                agreement: None, ..
            }
            | Self::Reset { agreement: None } => true,
            Self::Automations(asked) => shows(asked),
            Self::Bandwidth(asked) => *asked == BandwidthAsked::default(),
            Self::StopSeeding(asked) => asked.agreement.is_none(),
            Self::Uninstall(asked) => !asked.confirm && asked.agreement.is_none(),
            Self::Update(asked) => surveys(asked),
            _ => matches!(self.asked().rehearsal, Rehearsal::Reads),
        }
    }
}

/// Whether an automation is only shown.
const fn shows(asked: &Automating) -> bool {
    matches!(
        asked,
        Automating::List
            | Automating::CrossSeed(CrossSeedAction::Show)
            | Automating::Announce(AnnounceAction::Show)
            | Automating::PlaybackStats(PlaybackStatsAction::Show)
            | Automating::Cleanup(CleanupAction::Show)
            | Automating::Metrics(MetricsAction::Show | MetricsAction::Dashboard { .. })
            | Automating::Watched(WatchedAction::Show { .. })
    )
}

/// Whether an update says what there is to move and moves nothing.
const fn surveys(asked: &update::Asked) -> bool {
    !asked.confirm && asked.offer.is_none()
}

#[cfg(test)]
mod tests;
