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
    /// Who `server` says is in it now that each of `out` was kept out, each it was asked to switch
    /// off being off.
    ///
    /// # Errors
    ///
    /// Where one of those is on still as far as can be told, whatever switching them off answered.
    pub(crate) async fn read(
        server: &dyn source::Fills,
        out: &[(&Member, Out)],
    ) -> Result<Self, String> {
        let shut: Vec<&Member> = out
            .iter()
            .filter(|(_, why)| *why != Out::Removed)
            .map(|(member, _)| *member)
            .collect();
        if shut.is_empty() {
            return Ok(Self { after: Vec::new() });
        }
        let after = server
            .household()
            .await
            .map_err(|why| format!("whether they are switched off could not be read: {why}"))?;
        let is_off = |member: &&&Member| {
            let mut now = after.iter();
            now.any(|one| one.id == member.id && one.access.disabled)
        };
        match shut.iter().find(|member| !is_off(member)) {
            Some(on) => Err(format!("{} is not switched off", on.name)),
            None => Ok(Self { after }),
        }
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
                 not say that switching it off took that role. Take the role from them on \
                 {plugin}'s own page before lemonfiber reissue {name}, which takes no administrator"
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
            because,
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
        let mut is_in = false;
        let became = if self.is_lost(member) {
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
                 Take the role from them on {plugin}'s own page, then run lemonfiber reissue \
                 {name}, which takes no administrator, to switch the account on again, and they \
                 choose a new password"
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
        ),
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
        ),
    })
}

#[cfg(test)]
mod tests;
