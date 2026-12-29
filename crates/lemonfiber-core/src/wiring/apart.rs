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
        let watched = &self.watched.name;
        let signing = format!(
            "The household watches from {watched} and signs in there with an account made in \
             {watched} itself, so nobody can be invited from lemonfiber"
        );
        match self.accounts {
            Some(accounts) => format!(
                "{signing}. Whoever has an account in {} keeps it",
                accounts.name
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
