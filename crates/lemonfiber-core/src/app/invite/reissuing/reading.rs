//! What keeping a lost device out comes to, in words, where no new way in can be made.

use crate::error::Problem;
use crate::model::ShutOutBy;

/// Whose account it is and where it is held.
#[derive(Debug, Clone, Copy)]
pub(super) struct Kept<'k> {
    /// Whose device is lost.
    pub(super) name: &'k str,
    /// The host outside the stack that holds the account, where one does.
    pub(super) host: Option<&'k str>,
}

impl Kept<'_> {
    /// What doing `does` would come to, `here` at lemonfiber and `requests` at the request
    /// service, where there is one.
    pub(super) fn would(self, does: ShutOutBy, here: &str, requests: Option<String>) -> String {
        let name = self.name;
        let (first, last) = match does {
            ShutOutBy::SwitchOff => (
                format!(
                    "{name}'s account is switched off: nobody gets in with it, the lost device \
                     included, and every device of theirs is signed out of the media server and \
                     of lemonfiber. Every key made for them is revoked."
                ),
                format!(
                    "{name} cannot watch either until this is done again and a new way in can be \
                     made."
                ),
            ),
            ShutOutBy::EndHere => (here.to_owned(), self.stays_open()),
        };
        let said: Vec<String> = [Some(first), requests, Some(last)]
            .into_iter()
            .flatten()
            .collect();
        said.join(" ")
    }

    /// What `done`, which names what was done, says of it.
    pub(super) fn did(self, does: ShutOutBy, done: &Problem) -> String {
        match does {
            ShutOutBy::SwitchOff => format!(
                "{}. {}. Once that is put right, do this again: it switches the account on with a \
                 new way in.",
                done.summary, done.meaning
            ),
            ShutOutBy::EndHere => format!("{} {}", done.meaning, self.stays_open()),
        }
    }

    /// What nothing here ends, and who ends it where.
    fn stays_open(self) -> String {
        let name = self.name;
        match self.host {
            Some(host) => format!(
                "The lost device stays signed in at {host}, and whoever has it can go on watching. \
                 To end that, have it signed out at {host}, by {name} or by whoever manages that \
                 account there, or take {name} out of the household."
            ),
            None => format!(
                "The lost device may still get in at the media server, which was asked nothing. \
                 To end that, sign the device out or switch {name}'s account off in the media \
                 server itself, or do this again once it answers."
            ),
        }
    }
}
