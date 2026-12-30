//! The values the secret store holds, kept up with while the lines of a log are read.

use std::path::Path;
use std::time::SystemTime;

use crate::app::engine::first::withheld;
use crate::app::Ctx;
use crate::ports::docker::{LogLine, Stream};

/// What a reader is told where the secret store cannot be read.
pub(super) const UNREAD: &str = "the lines are withheld: the secrets to hide could not be read";

/// When a file was last written and how long it is, or nothing where it is not there.
type Stamp = Option<(SystemTime, u64)>;

/// What is hidden from the lines of one read.
pub(super) struct Hiding {
    /// The stamp of the store as it was last read; nothing before it was.
    read: Option<Stamp>,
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
            held: None,
            seen: Vec::new(),
        }
    }

    /// The store read again where it changed since it was last read, and what the reader is
    /// told where it cannot be.
    pub(super) fn renewed(&mut self, ctx: &Ctx) -> Option<LogLine> {
        let now = crate::settings::secrets_at(ctx).and_then(|at| stamp(&at));
        if self.held.is_some() && self.read == Some(now) {
            return None;
        }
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

    /// `line` with each value hidden; hidden whole while the store cannot be read.
    pub(super) fn shown(&self, line: &str) -> String {
        withheld::text(self.held.as_deref(), line)
    }
}

/// When the file at `path` was last written and how long it is.
fn stamp(path: &Path) -> Stamp {
    let found = std::fs::metadata(path).ok()?;
    Some((found.modified().ok()?, found.len()))
}

#[cfg(test)]
mod tests;
