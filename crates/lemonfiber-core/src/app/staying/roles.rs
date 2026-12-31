//! The role of administrator in older data that comes back: taken again from whoever does not
//! have it now. What came of it is read back from the service, never taken from an answer.

use lemonfiber_contract::capabilities::identity::source;

use super::{Out, Staying};
use crate::app::putting_back::Noted;
use crate::ports::service::{Allowed, Member};

impl Staying {
    /// Whether `member` of the older data administers the service there and is in the household
    /// without that role now.
    pub(crate) fn ended_role(&self, member: &Member) -> bool {
        let mut now = self.now.iter().flatten();
        member.access.administrator
            && now.any(|one| one.id == member.id && !one.access.administrator)
    }
}

/// Everybody in the service once whoever does not belong in it is switched off, as it says then.
pub(crate) struct Roles {
    /// Each of them; nobody where none was switched off.
    after: Vec<Member>,
}

impl Roles {
    /// Who `server` says is in it now that each of `out` was kept out: each it was asked to switch
    /// off is off, or lost the role alone where that is all they were to lose.
    ///
    /// # Errors
    ///
    /// Where one of those is on still as far as can be told, whatever switching them off answered.
    pub(crate) async fn read(
        server: &dyn source::Fills,
        out: &[(&Member, Out)],
    ) -> Result<Self, String> {
        let shut = || out.iter().filter(|(_, why)| *why != Out::Removed);
        if shut().next().is_none() {
            return Ok(Self { after: Vec::new() });
        }
        let after = server
            .household()
            .await
            .map_err(|why| format!("whether they are switched off could not be read: {why}"))?;
        let is_settled = |(member, why): &&(&Member, Out)| {
            let mut now = after.iter().filter(|one| one.id == member.id);
            now.any(|one| {
                one.access.disabled || (*why == Out::Demoted && !one.access.administrator)
            })
        };
        let on = shut()
            .find(|one| !is_settled(one))
            .map(|(on, _)| on.name.clone());
        match on {
            Some(name) => Err(format!("{name} is not switched off")),
            None => Ok(Self { after }),
        }
    }

    /// Whether `member` is switched on.
    fn is_on(&self, member: &Member) -> bool {
        let mut after = self.after.iter();
        after.any(|one| one.id == member.id && !one.access.disabled)
    }

    /// Whether `member`, who administered the service in the older data, does no more.
    fn is_lost(&self, member: &Member) -> bool {
        let mut after = self.after.iter();
        member.access.administrator
            && after.any(|one| one.id == member.id && !one.access.administrator)
    }

    /// `member` as they are named: an administrator only where that role is gone from their
    /// account and `staying` has them administer the service now, so they may be given it again.
    pub(crate) fn named(&self, staying: &Staying, member: &Member) -> Member {
        let mut named = member.clone();
        named.access.administrator = self.is_lost(member) && !staying.ended_role(member);
        named
    }

    /// What is said beside it of the role of `member`, who is switched off in `plugin`: that they
    /// have it still as far as can be told, or that one taken from them since is gone again.
    pub(crate) fn said(&self, staying: &Staying, member: &Member, plugin: &str) -> Option<Noted> {
        let name = &member.name;
        let because = if !member.access.administrator {
            return None;
        } else if !self.is_lost(member) {
            format!(
                "their account administered {plugin} in the data that came back, and {plugin} does \
                 not say that switching it off took that role. {}",
                by_hand(plugin, name)
            )
        } else if staying.ended_role(member) {
            format!(
                "the role of administrator that was taken from them since is gone from the data \
                 that came back too. {plugin} itself can give it again"
            )
        } else {
            return None;
        };
        Some(Noted {
            target: name.clone(),
            because: because.into(),
        })
    }

    /// Switch `member`, who was switched off to take a role they do not have now, on again as the
    /// member they are, with their password: what is said of them in `plugin`, and whether they are
    /// in. Where their account administers `server` still, as far as can be told, or cannot be
    /// switched on, it stays off, and what lets them in again is said.
    pub(crate) async fn let_in(
        &self,
        server: &dyn source::Fills,
        member: &Member,
        plugin: &str,
    ) -> (Noted, bool) {
        let name = &member.name;
        let mut is_in = self.is_on(member);
        let became = if is_in {
            member_again(plugin)
        } else if self.is_lost(member) {
            match server.claimable(&member.id, &Allowed::default()).await {
                Ok(()) => {
                    is_in = true;
                    format!(
                        "{}. Where you had set how many wrong passwords lock their account there, \
                         set that again too",
                        member_again(plugin)
                    )
                }
                Err(why) => format!(
                    "it was taken again by switching the account off, and it could not be switched \
                     on again ({why}), so it stays off. Run lemonfiber reissue {name} to switch it \
                     on, and they choose a new password. {plugin} itself can give the role again \
                     after that"
                ),
            }
        } else {
            format!(
                "their account is switched off: {plugin} does not say that this took the role. \
                 {}. They choose a new password then",
                by_hand(plugin, name)
            )
        };
        (ended(member, plugin, &became), is_in)
    }
}

/// What is said of `member`, who lost the role in `plugin` and was never switched off for it.
pub(crate) fn taken_alone(member: &Member, plugin: &str) -> Noted {
    ended(member, plugin, &member_again(plugin))
}

/// What is said of a role in `plugin` that is gone again from an account that is switched on.
fn member_again(plugin: &str) -> String {
    format!(
        "it was taken again: they sign in as a member, with the password that data holds. {plugin} \
         itself can give the role again"
    )
}

/// What is said of `member`, whose role in `plugin` was taken from them since the older data was
/// copied, `became` being what came of it.
fn ended(member: &Member, plugin: &str, became: &str) -> Noted {
    Noted {
        target: member.name.clone(),
        because: format!(
            "their account administered {plugin} in the data that came back, a role taken from \
             them since, so {became}"
        )
        .into(),
    }
}

/// What is said beside it where `member` administered `plugin`, whose account is switched off.
pub(super) fn role_lost(member: &Member, plugin: &str) -> String {
    if !member.access.administrator {
        return String::new();
    }
    format!(
        ". They administered {plugin} and come back as a member: make them administrator again \
         in {plugin} once they have chosen a new password, and not before, since reissue takes \
         no administrator"
    )
}

/// What is said of `member`, whose account in `plugin` stays switched off as it was: nothing
/// but where they administer it in the older data, a role that switching it off takes away.
pub(crate) fn role_taken(member: &Member, plugin: &str) -> Option<Noted> {
    member.access.administrator.then(|| Noted {
        target: member.name.clone(),
        because: format!(
            "their account is switched off, as before, and it administered {plugin} in the data \
             that came back. It lost that role, so switched on again it is a member's"
        )
        .into(),
    })
}

/// What takes the role from `name`, who is switched off in `plugin` and has it still, and gives
/// them a new way in.
fn by_hand(plugin: &str, name: &str) -> String {
    format!(
        "On {plugin}'s own page, switch the account on and take the role from them, in one save \
         where that page allows it: {plugin} may refuse to take the role while the account stays \
         off. Then run lemonfiber reissue {name} straight away: until that is done, the password \
         that data holds opens the account"
    )
}

/// Why the older data of `plugin` cannot be let in: `name` administers it there, and its adapter,
/// which comes back with that data, does not switch such an account off for `why`.
pub(crate) fn unshut(name: &str, plugin: &str, why: &str) -> String {
    format!(
        "{name} administers {plugin} in the older data and must not come back that way, and \
         {plugin}'s adapter of that version does not take that from an account ({why}). That \
         adapter comes back with the older data, so undoing this update again ends the same way, \
         also once {plugin} was updated"
    )
}

#[cfg(test)]
mod tests;
