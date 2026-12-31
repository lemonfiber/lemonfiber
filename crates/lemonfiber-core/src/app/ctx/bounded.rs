//! The one length of time an act gives everything it waits for.
//!
//! An act waits in many places: for a guard before what runs behind it, for each service, for
//! the adapter in front of it, for a claim to settle. What an operator is told beforehand is one
//! length, so the act begins it once and every wait in it ends by the same moment, whichever
//! waits came before.

use std::future::Future;
use std::time::{Duration, SystemTime};

use super::Ctx;
use crate::patience::Patience;

/// How long a wait that begins with no time left may still look, once.
const LOOK: Duration = Duration::from_secs(5);

/// When what an act waits for has had its time, and how long that was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Bound {
    whole: Duration,
    until: SystemTime,
}

impl Ctx {
    /// The same context, everything it waits for ending within `whole` of now, or by the end of
    /// the bound it is held to already, where that comes first.
    pub(crate) fn bounded(&self, whole: Duration) -> Box<Self> {
        let until = self.seams.clock.now() + whole;
        let mut bounded = self.clone();
        bounded.bound = self
            .bound
            .filter(|held| held.until <= until)
            .or(Some(Bound { whole, until }));
        Box::new(bounded)
    }

    /// When what this waits for has had its time: the end of its bound, or of the patience of a
    /// start that begins now where it is held to none.
    pub(crate) fn deadline(&self) -> SystemTime {
        self.bound.map_or_else(
            || self.seams.clock.now() + self.patience,
            |bound| bound.until,
        )
    }

    /// How long the whole of what this is held to is, however much of it is gone.
    pub(crate) fn whole(&self) -> Duration {
        self.bound.map_or(self.patience, |bound| bound.whole)
    }

    /// How much of that is left.
    pub(crate) fn left(&self) -> Duration {
        self.deadline()
            .duration_since(self.seams.clock.now())
            .unwrap_or_default()
    }

    /// Ask as `patience` has it until an answer is `done`, and never past the bound this is held
    /// to: the last answer, `first` where none came after it. Where there is no `first`, it asks
    /// at once, and once even where no time is left.
    pub(crate) async fn until<T, Asking, Asked>(
        &self,
        patience: Patience,
        first: Option<T>,
        mut ask: Asking,
        done: impl Fn(&T) -> bool,
    ) -> Option<T>
    where
        Asking: FnMut() -> Asked,
        Asked: Future<Output = T>,
    {
        let mut last = first;
        let mut asked = 0;
        loop {
            let mut most = LOOK;
            if let Some(answer) = &last {
                if done(answer) || asked >= patience.asks || self.spent() {
                    return last;
                }
                tokio::time::sleep(self.at_most(patience.between)).await;
                asked += 1;
                most = Duration::ZERO;
            }
            let asking = ask();
            let answer = if self.bound.is_some() {
                let within = self.left().max(most);
                tokio::time::timeout(within, asking).await.ok()
            } else {
                Some(asking.await)
            };
            match answer {
                Some(answer) => last = Some(answer),
                None => return last,
            }
        }
    }

    /// `between`, or what is left of the bound this is held to where that is less.
    fn at_most(&self, between: Duration) -> Duration {
        if self.bound.is_some() {
            between.min(self.left())
        } else {
            between
        }
    }

    /// Whether the bound this is held to is over.
    fn spent(&self) -> bool {
        self.bound.is_some() && self.left().is_zero()
    }
}

#[cfg(test)]
mod tests;
