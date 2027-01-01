//! This machine's clock and its random bytes, as Lunarlight's components ask for them.

use std::sync::Arc;

use lunarlight_clock::Timestamp;
use lunarlight_rand::RandomError;

use crate::app::Ctx;
use crate::ports::random::Random;
use crate::ports::time::Clock;

/// The machine a command runs on.
#[derive(Clone)]
pub(crate) struct Machine {
    clock: Arc<dyn Clock>,
    random: Arc<dyn Random>,
}

impl Machine {
    /// The machine `ctx` runs on.
    pub(crate) fn of(ctx: &Ctx) -> Self {
        Self {
            clock: Arc::clone(&ctx.seams.clock),
            random: Arc::clone(&ctx.seams.random),
        }
    }
}

impl lunarlight_clock::Clock for Machine {
    /// Now; 1970 where the clock stands at a time no calendar holds.
    fn now(&self) -> Timestamp {
        Timestamp::try_from(self.clock.now()).unwrap_or_default()
    }
}

impl lunarlight_rand::Random for Machine {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        let drawn = self.random.bytes(bytes.len());
        let Some(drawn) = drawn.filter(|drawn| drawn.len() == bytes.len()) else {
            return Err(RandomError::Unavailable {
                detail: "this machine gave fewer random bytes than asked".to_owned(),
            });
        };
        bytes.copy_from_slice(&drawn);
        Ok(())
    }
}
