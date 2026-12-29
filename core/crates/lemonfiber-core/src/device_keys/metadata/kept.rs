//! The authenticator metadata kept: the newest file imported, as it was downloaded, and
//! what the listing says of it.

use serde::{Deserialize, Serialize};

use super::Metadata;
use crate::device_keys::Held;

/// The file kept, and what was read from it when it was imported.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The file, as it was downloaded.
    #[serde(default)]
    pub file: String,
    /// What the listing says of it, where a file is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<Held>,
}

/// What is said of the file kept: what the listing says of it, and not the file.
impl std::fmt::Debug for Kept {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Kept")
            .field("held", &self.held)
            .finish_non_exhaustive()
    }
}

/// What the listing says of the file kept, read past the file without holding it.
#[derive(Debug, Default, Deserialize)]
pub struct Said {
    /// What the listing says of it, where a file is kept.
    #[serde(default)]
    pub held: Option<Held>,
}

impl Kept {
    /// The metadata the file kept holds, where one is kept and still reads as the file
    /// imported.
    #[must_use]
    pub fn metadata(&self) -> Option<Metadata> {
        let held = self.held.as_ref()?;
        super::read_kept(&self.file).filter(|metadata| metadata.serial == held.serial)
    }
}

#[cfg(test)]
mod tests;
