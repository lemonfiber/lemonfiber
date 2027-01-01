//! The core's clock, told to the engine that answers the queries.

use std::sync::Arc;

use lemonfiber_ports::time::Clock;
use lunarlight_clock::Timestamp;

/// The core's clock as the engine reads the time by.
#[derive(Clone)]
pub(super) struct Ticking(pub(super) Arc<dyn Clock>);

impl lunarlight_clock::Clock for Ticking {
    /// Now; 1970 where the clock stands at a time no calendar holds.
    fn now(&self) -> Timestamp {
        Timestamp::try_from(self.0.now()).unwrap_or_default()
    }
}
