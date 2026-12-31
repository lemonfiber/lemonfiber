//! Whether the media server the household watches from is the one its accounts are in.

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::media::serve;

use super::{Filler, Fillers};

/// A media server the household watches from that holds none of the accounts lemonfiber
/// makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Apart<'f> {
    /// The media server the household watches from.
    pub(crate) watched: &'f Filler,
    /// The one its accounts are in, where one is.
    pub(crate) accounts: Option<&'f Filler>,
}

impl Apart<'_> {
    /// What it means for whoever lives here, in one sentence for each thing.
    #[must_use]
    pub(crate) fn said(&self) -> String {
        self.opening("The household")
    }

    /// [`Self::said`] of a household a choice would leave so.
    #[must_use]
    pub(crate) fn chosen(&self) -> String {
        self.opening("With this choice the household")
    }

    /// What it means, `household` opening it. Two services called the same are each named
    /// with their id.
    fn opening(&self, household: &str) -> String {
        let alike = self
            .accounts
            .is_some_and(|accounts| accounts.name == self.watched.name);
        let called = |one: &Filler| {
            if alike {
                format!("{} ({})", one.name, one.id)
            } else {
                one.name.clone()
            }
        };
        let watched = called(self.watched);
        let signing = format!(
            "{household} watches from {watched} and signs in there with an account made in \
             {watched} itself, so nobody can be invited from lemonfiber"
        );
        match self.accounts.map(called) {
            Some(accounts) => format!(
                "{signing}. lemonfiber signs the household in through {accounts}. Whoever has \
                 an account in {accounts} keeps it"
            ),
            None => signing,
        }
    }
}

/// The media server the household watches from among `fillers`, where its accounts are in
/// another; or in none, and it is `open` to the household itself.
#[must_use]
pub(crate) fn apart(fillers: &Fillers, open: bool) -> Option<Apart<'_>> {
    let server = |capability: &str| {
        let (filler, _) = fillers.filling(capability)?;
        Some(fillers.fronted_by(filler).unwrap_or(filler))
    };
    let watched = server(serve::CAPABILITY)?;
    let accounts = server(source::CAPABILITY);
    match accounts {
        Some(accounts) if accounts.id == watched.id => None,
        None if !open => None,
        accounts => Some(Apart { watched, accounts }),
    }
}

#[cfg(test)]
mod tests;
