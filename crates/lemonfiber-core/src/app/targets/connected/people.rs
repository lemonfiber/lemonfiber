//! The accounts lemonfiber makes for people on a media server it does not run.
//!
//! An account there that lemonfiber did not write down as one it made is somebody's who was
//! there before it, whatever its name: it is never changed, limited, reset, switched off or
//! removed.

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::client::Judged;
use serde::Deserialize;

use super::{begin, posted, settle, Account, Connected, Ledger};
use crate::ports::service::Member;

/// Said of an account lemonfiber did not write down as one it made.
pub(super) const THERE_BEFORE: &str =
    "this person had an account on that media server before lemonfiber, so it was left as it is";

/// Said of an act that would make somebody an administrator there.
pub(super) const NO_ADMINISTRATOR: &str =
    "lemonfiber makes nobody an administrator of a media server it does not run";

/// Said of a session on an account lemonfiber did not write down as one it made.
pub(super) const ONLY_THEM: &str =
    "this person had an account on that media server before lemonfiber, so only they can use it, \
     signed in with their own password";

/// Which account an act is on, as every act on one names it.
#[derive(Deserialize)]
pub(super) struct On {
    pub(super) id: String,
}

/// Whose account an act is done as, as every such act names it.
#[derive(Deserialize)]
pub(super) struct Them {
    pub(super) member: String,
}

impl Ledger<'_> {
    /// Whether an act on a person's account may be asked: one that makes an account, and one
    /// on an account lemonfiber made.
    pub(super) fn asking_of_a_person(&self, call: Judged<'_>) -> Result<(), String> {
        match call.operation {
            "invite" => {
                let asked: source::invite::Asked = posted(call.asked)?;
                self.change(&|connected| begin(&mut connected.inviting, &asked.name))
            }
            "claim" => {
                let asked: source::claim::Asked = posted(call.asked)?;
                self.one_of_ours(&|one| one.name == asked.name)
            }
            "reset" => {
                let asked: source::reset::Asked = posted(call.asked)?;
                if asked.owed {
                    return Err(NO_ADMINISTRATOR.to_owned());
                }
                self.one_of_ours(&|one| one.id == asked.id)
            }
            _ => {
                let on: On = posted(call.asked)?;
                self.one_of_ours(&|one| one.id == on.id)
            }
        }
    }

    /// Write down what the answer of an act on a person's account says was made or removed.
    pub(super) fn answering_of_a_person(
        &self,
        call: Judged<'_>,
        answer: &str,
    ) -> Result<(), String> {
        match call.operation {
            "invite" => {
                let asked: source::invite::Asked = posted(call.asked)?;
                let made: Member = posted(answer)?;
                self.change(&|connected| {
                    connected.inviting.retain(|name| *name != asked.name);
                    forgotten(connected, &made.id);
                    connected.people.push(Account {
                        name: made.name.clone(),
                        id: made.id.clone(),
                    });
                })
            }
            "withdraw" => {
                let on: On = posted(call.asked)?;
                self.change(&|connected| forgotten(connected, &on.id))
            }
            _ => Ok(()),
        }
    }

    /// Forget that somebody was invited, the ask never having reached the server.
    pub(super) fn uninvited(&self, call: Judged<'_>) -> Result<(), String> {
        let asked: source::invite::Asked = posted(call.asked)?;
        self.change(&|connected| settle(&mut connected.inviting, &asked.name))
    }

    /// Whether `which` is an account lemonfiber made for somebody there.
    fn one_of_ours(&self, which: &dyn Fn(&Account) -> bool) -> Result<(), String> {
        if self.made()?.people.iter().any(which) {
            Ok(())
        } else {
            Err(THERE_BEFORE.to_owned())
        }
    }
}

/// Take the account `id` out of those lemonfiber made.
fn forgotten(connected: &mut Connected, id: &str) {
    connected.people.retain(|one| one.id != id);
}

#[cfg(test)]
mod tests;
