//! The values the secret store holds, kept up with while the lines of a log are read.

use std::time::Duration;

use tokio::sync::mpsc::Receiver;
use tokio::time::MissedTickBehavior;

use crate::app::engine::first::withheld;
use crate::app::Ctx;
use crate::ports::docker::{LogLine, Stream};
use crate::settings::stamped::{stamp, Stamp};

/// What a reader is told where the secret store cannot be read.
pub(super) const UNREAD: &str = "the lines are withheld: the secrets to hide could not be read";

/// How often the store is looked at while no line arrives.
const AGAIN: Duration = Duration::from_secs(1);

/// What is hidden from the lines of one read.
pub(super) struct Hiding {
    /// The stamp of the store as it was last read; nothing before it was.
    read: Option<Stamp>,
    /// How many secrets the run had met as it was last read.
    met: u64,
    /// Every value it has held since the read began, or nothing while it cannot be read.
    held: Option<Vec<String>>,
    /// Every value seen in it, kept while it cannot be read.
    seen: Vec<String>,
}

impl Hiding {
    /// Nothing read yet.
    pub(super) const fn new() -> Self {
        Self {
            read: None,
            met: 0,
            held: None,
            seen: Vec::new(),
        }
    }

    /// The store read again where it changed or the run met a secret since, and what the reader is
    /// told where it cannot be.
    pub(super) fn renewed(&mut self, ctx: &Ctx) -> Option<LogLine> {
        let now = crate::settings::secrets_at(ctx).and_then(|at| stamp(&at));
        let met = ctx.withheld.met();
        if self.held.is_some() && self.read == Some(now) && self.met == met {
            return None;
        }
        self.met = met;
        let first = self.read.replace(now).is_none();
        let could = self.held.is_some();
        self.held = withheld::held(ctx).map(|values| {
            self.seen.extend(values);
            self.seen = withheld::longest_first(std::mem::take(&mut self.seen));
            self.seen.clone()
        });
        (self.held.is_none() && (first || could)).then(|| LogLine {
            service: crate::PRODUCT.to_owned(),
            stream: Stream::Stderr,
            stamped: None,
            line: UNREAD.to_owned(),
        })
    }

    /// Hand each of `lines` to the narrator as it arrives, with each value hidden, and answer
    /// how many there were. The store is read again before each line and every
    /// [`AGAIN`] while none arrives, so a value replaced on a service that says nothing is
    /// hidden from its next line.
    pub(super) async fn handed_on(&mut self, ctx: &Ctx, mut lines: Receiver<LogLine>) -> u64 {
        let mut again = tokio::time::interval(AGAIN);
        again.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut seen = 0_u64;
        loop {
            let arrived = tokio::select! {
                biased;
                line = lines.recv() => Some(line),
                _ = again.tick() => None,
            };
            if let Some(told) = self.renewed(ctx) {
                ctx.narrator.logged(&told).await;
            }
            match arrived {
                Some(Some(mut line)) => {
                    seen += 1;
                    line.line = self.shown(&line.line);
                    ctx.narrator.logged(&line).await;
                }
                Some(None) => return seen,
                None => {}
            }
        }
    }

    /// `line` with each value hidden; hidden whole while the store cannot be read.
    pub(super) fn shown(&self, line: &str) -> String {
        withheld::text(self.held.as_deref(), line)
    }
}

#[cfg(test)]
mod tests;
