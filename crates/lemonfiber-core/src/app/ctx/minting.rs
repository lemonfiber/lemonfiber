//! Making a secret, and telling the masking of it before anybody else hears of it.

use super::Ctx;
use crate::keys::{Claim, Secret};
use crate::ports::random::Random;

/// What is made as a secret.
pub(crate) trait Minted {
    /// The secret as it is handed over.
    fn secret(&self) -> &str;
}

impl Minted for String {
    fn secret(&self) -> &str {
        self
    }
}

impl Minted for Secret {
    fn secret(&self) -> &str {
        self.as_str()
    }
}

impl Minted for Claim {
    fn secret(&self) -> &str {
        self.as_str()
    }
}

impl Ctx {
    /// The secret `mint` makes, which nothing said from now on in this run repeats; nothing where
    /// `mint` makes none.
    pub(crate) fn minting<T: Minted>(
        &self,
        mint: impl FnOnce(&dyn Random) -> Option<T>,
    ) -> Option<T> {
        let made = mint(self.seams.random.as_ref())?;
        self.withheld.learned(made.secret());
        Some(made)
    }
}

#[cfg(test)]
mod tests;
