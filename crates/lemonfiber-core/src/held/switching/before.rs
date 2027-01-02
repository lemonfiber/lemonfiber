//! What a place was before a switch, by which one that was cut off is put back.

use std::io::Result;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{DISCARDED, Place, REPLACED, dropped, there};

/// A place before a switch, and whether anything was there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Before {
    /// The place.
    pub place: Place,
    /// Whether it was there.
    pub was_there: bool,
}

impl Before {
    /// `place` as it is now.
    #[must_use]
    pub fn of(place: &Place) -> Self {
        Self {
            was_there: there(&place.at),
            place: place.clone(),
        }
    }

    /// Put the place back as it was, however far a switch of it had come, with the copy that
    /// was to go there staged again.
    fn returned(&self) -> Result<()> {
        let place = &self.place;
        if place.is_within() {
            let recorded = place.recorded()?;
            return recorded.map_or(Ok(()), |record| place.unwound(&record));
        }
        let replaced = place.named(REPLACED);
        let is_new = there(&replaced) || (!self.was_there && !there(&place.staged()));
        if is_new && there(&place.at) {
            std::fs::rename(&place.at, place.staged())?;
        }
        if place.stands(&replaced)? {
            std::fs::rename(&replaced, &place.at)?;
        }
        Ok(())
    }
}

/// Put every one of `before` back as it was, whichever of them a switch that was cut off had
/// reached, and answer what nothing needs any more. Cut off itself, it is asked again.
///
/// # Errors
///
/// What the platform said where one cannot be read or renamed.
pub fn returned(before: &[Before], time: u64) -> Result<Vec<PathBuf>> {
    let mut discarded = Vec::new();
    for one in before.iter().rev() {
        one.returned()?;
        dropped(&one.place, time)?;
        discarded.extend(one.place.every(DISCARDED)?);
    }
    Ok(discarded)
}
