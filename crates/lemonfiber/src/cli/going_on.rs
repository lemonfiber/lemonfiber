//! Which of what was typed goes on for as long as it is left.

use super::{Beside, HouseholdCommand, MetricsCommand, PlaybackStatsCommand, Request};

impl Request {
    /// Whether it goes on for as long as it is left, so that what holds its start up is waited
    /// for rather than its end.
    #[must_use]
    pub const fn goes_on(&self) -> bool {
        matches!(
            self,
            Self::Watch { .. }
                | Self::Upkeep
                | Self::Household {
                    action: Some(HouseholdCommand::Expiring {
                        after: None,
                        never: false
                    }),
                    ..
                }
                | Self::Beside(
                    Beside::Metrics(MetricsCommand::Scrape)
                        | Beside::PlaybackStats(PlaybackStatsCommand::Record)
                )
        )
    }
}
