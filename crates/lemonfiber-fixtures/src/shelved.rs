//! A media server's library, answering whether it holds a title as a test scripts it.

use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_ports::media::TitleKind;
use lemonfiber_ports::service::{Failure, Library};

/// A library answering every question about what it holds alike, or for titles of one kind
/// alone, or as one that cannot be reached where it was given no answer.
pub struct Shelf {
    holds: Option<bool>,
    only: Option<TitleKind>,
    after: Option<Duration>,
}

impl Shelf {
    /// A library answering whether it holds anything with `holds`, or not answering where
    /// that is nothing.
    #[must_use]
    pub const fn holding(holds: Option<bool>) -> Self {
        Self {
            holds,
            only: None,
            after: None,
        }
    }

    /// A library holding titles of `kind` alone.
    #[must_use]
    pub const fn holding_only(kind: TitleKind) -> Self {
        Self {
            holds: Some(true),
            only: Some(kind),
            after: None,
        }
    }

    /// The same library, taking this long over every question about what it holds.
    #[must_use]
    pub const fn after(mut self, after: Duration) -> Self {
        self.after = Some(after);
        self
    }
}

#[async_trait]
impl Library for Shelf {
    async fn has_item(&self, kind: TitleKind, _term: &str) -> Result<bool, Failure> {
        held(self, kind).await
    }

    async fn rescan(&self) -> Result<(), Failure> {
        Ok(())
    }
}

/// Whether `shelf` holds a title of `kind`, once it has taken its time.
async fn held(shelf: &Shelf, kind: TitleKind) -> Result<bool, Failure> {
    if let Some(after) = shelf.after {
        tokio::time::sleep(after).await;
    }
    shelf
        .holds
        .map(|holds| holds && shelf.only.is_none_or(|only| only == kind))
        .ok_or_else(|| Failure::Unavailable {
            service: "jellyfin".to_owned(),
        })
}

#[cfg(test)]
mod tests;
