//! The role of administrator in older data that comes back: taken again from whoever does not
//! have it now, and read back, since not every adapter takes it where it switches an account off.

use lemonfiber_contract::capabilities::identity::source;

use super::{Out, Staying};
use crate::app::putting_back::Noted;
use crate::ports::service::{Allowed, Member};

/// Who administers the service once everybody who does not belong in it is switched off.
pub(crate) struct Roles {
    /// Everybody in it then, where one of those administered it in the older data and it said.
    after: Option<Vec<Member>>,
}

impl Roles {
    /// Who administers `server` now that each of `out` was kept out of it.
    pub(crate) async fn read(server: &dyn source::Fills, out: &[(&Member, Out)]) -> Self {
        let administered =
            |(member, why): &(&Member, Out)| member.access.administrator && *why != Out::Removed;
        let after = if out.iter().any(administered) {
            server.household().await.ok()
        } else {
            None
        };
        Self { after }
    }

    /// Whether `member`, who administered the service in the older data, does no more.
    fn is_lost(&self, member: &Member) -> bool {
        let mut after = self.after.iter().flatten();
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
    /// member they are, with their password: what is said of them in `plugin`.
    ///
    /// # Errors
    ///
    /// Where their account administers `server` still, as far as can be told, or could not be
    /// switched on: it stays off.
    pub(crate) async fn let_in(
        &self,
        server: &dyn source::Fills,
        member: &Member,
        plugin: &str,
    ) -> Result<Noted, String> {
        let name = &member.name;
        if !self.is_lost(member) {
            return Err(format!(
                "{name} administered {plugin} in that data and does not now, and {plugin} does not \
                 say that the role is gone from their account"
            ));
        }
        let on = server.claimable(&member.id, &Allowed::default()).await;
        on.map_err(|why| {
            format!(
                "{name} was switched off to take a role they do not have now, and could not be \
                 switched on again: {why}"
            )
        })?;
        Ok(Noted {
            target: name.clone(),
            because: format!(
                "their account administered {plugin} in the data that came back, a role taken from \
                 them since, so it was taken again: they sign in as a member, with the password \
                 that data holds. {plugin} itself can give the role again. Where you had set how \
                 many wrong passwords lock their account there, set that again too"
            ),
        })
    }
}

#[cfg(test)]
mod tests;
