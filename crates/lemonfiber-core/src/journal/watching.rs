//! What a change on record says the household watched, and that change without it.

use super::{Change, Kind};
use crate::ports::service::CuratorId;

impl Change {
    /// The title this change says the household watched, as the curator it was asked of and
    /// that curator's id for it.
    #[must_use]
    pub fn watched(&self) -> Option<(&str, &CuratorId)> {
        if let Kind::Cleaned {
            title,
            evidence: Some(_),
            ..
        } = &self.kind
        {
            return Some((&self.target, title));
        }
        None
    }

    /// This change without what it says the household watched.
    #[must_use]
    pub(crate) fn unwatched(mut self) -> Self {
        if let Kind::Cleaned { evidence, .. } = &mut self.kind {
            *evidence = None;
        }
        self
    }
}
