//! Who was in the household before older data of it comes back, and who of that data was not:
//! what the service holding the accounts said while it still ran, and whoever lemonfiber
//! noted as removed.

use std::sync::Arc;

use lemonfiber_contract::capabilities::{identity::source, owner::claim};
use lemonfiber_manifest::Manifest;
use serde::{Deserialize, Serialize};

use super::putting_back::Noted;
use super::Ctx;
use crate::config::MEDIA_SERVER_ADMIN_USER;
use crate::plugin::{Installed, Placed};
use crate::ports::service::{Member, Untried};
pub(crate) use older::{Changes, Older};
pub(crate) use opening::{is_offered, untold, Openings};
pub(crate) use own::{
    given_where_none, held_or_made, own_refused, own_secured, own_shut_out, withheld, Unsecured,
};

pub(crate) mod alone;
mod older;
mod opening;
mod own;
pub(crate) mod removals;

/// Who was in the household before older data of it comes back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Staying {
    /// Everybody in it, where the service that holds the accounts said.
    pub(crate) now: Option<Vec<Member>>,
    /// Everybody noted as removed since that data was copied, by identity.
    pub(crate) removed: Vec<String>,
    /// What it said of the passwords changed since that data was copied, where it was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) changed: Option<Changes>,
    /// Which of them opened without a password then, where that was tried.
    pub(crate) opens: Openings,
    /// Each the operator keeps out, by identity.
    #[serde(default)]
    pub(crate) barred: Vec<String>,
}

/// What somebody of the older data was before it came back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Out {
    /// Removed by lemonfiber.
    Removed,
    /// Not in the household, and nothing says why.
    Gone,
    /// In it, with their account switched off, or switched off in the older data where nobody
    /// says who is in it.
    Off,
    /// In it, with their account switched on, which the older data holds switched off.
    Shut,
    /// In it, as far as can be told, and without a password in the older data alone: anybody
    /// who knows their name would sign in.
    Open,
    /// In it, and with a password in the older data that was taken off since.
    Reset,
    /// In it, and whether their account in the older data asks for a password could not be
    /// told, for this reason.
    Untold(Untried),
}

/// Everybody of the older data who does not belong in the household.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Among<'a> {
    /// Each of them, with why.
    pub(crate) out: Vec<(&'a Member, Out)>,
    /// Who does not either, and stays as the last who administers that service.
    pub(crate) last: Option<&'a Member>,
    /// Lemonfiber's own account and the only one left that administers that service, where it
    /// has no password, as before.
    pub(crate) bare: Vec<&'a Member>,
    /// Each who stays whatever is said of them, whom the older data holds without the password
    /// they have, or may have: nobody but this machine may reach the service until one is set.
    pub(crate) unlocked: Vec<&'a Member>,
    /// Each who stays with the password of the older data, of whom could not be told whether it
    /// was taken off since.
    pub(crate) unsure: Vec<&'a Member>,
    /// Each other who stays with an account that opens without a password, as before.
    pub(crate) open: Vec<&'a Member>,
    /// Each who stays with an account whose sign-in one and the same outside service answers,
    /// with the name the server has for it.
    pub(crate) outside: Vec<(&'a Member, String)>,
    /// Whether anybody but whoever is noted as removed could be told apart.
    pub(crate) is_told: bool,
}

impl Staying {
    /// Who is in the household as the service holding the accounts says now, `removed` being
    /// noted as removed: an answer naming nobody who administers that service is none.
    pub(crate) async fn asked(ctx: &Ctx, manifest: &Manifest, removed: Vec<String>) -> Self {
        let now = household(ctx, manifest)
            .await
            .map(|(_, all)| all)
            .filter(|all| all.iter().any(|one| one.access.administrator));
        Self {
            now,
            removed,
            ..Self::default()
        }
    }

    /// The same, with each account that is switched on in `running`, the version installed,
    /// tried once without a password, but lemonfiber's own and one whose invitation nobody took
    /// up yet.
    pub(crate) async fn trying(
        mut self,
        ctx: &Ctx,
        manifest: &Manifest,
        running: &Installed,
    ) -> Self {
        if let Some((server, now)) = super::targets::identity(ctx, manifest)
            .await
            .zip(self.now.as_ref())
        {
            self.opens = Openings::tried(ctx, (running, server.as_ref()), now.iter()).await;
        }
        self
    }

    /// The same for another copy of that data, with each of `removed` taken out since as well:
    /// whose password was changed since that copy nobody was asked.
    pub(crate) fn since(mut self, removed: Vec<String>) -> Self {
        self.changed = Some(Changes::Untold);
        for id in removed {
            if !self.removed.contains(&id) {
                self.removed.push(id);
            }
        }
        self
    }

    /// Each of `older` whom it matters of whether the older data opens their account without a
    /// password: whoever is not kept out for another reason.
    pub(crate) fn asks_of<'a>(&self, older: &'a [Member]) -> impl Iterator<Item = &'a Member> {
        let telling = self.telling(older);
        older.iter().filter(move |member| {
            !matches!(
                telling.out(member, &Openings::default()),
                Some(Out::Removed | Out::Gone | Out::Off | Out::Shut)
            )
        })
    }

    /// The same, counting what the service said of who is in the household as no answer where
    /// no account it held is one of `older` by its identity.
    fn telling(&self, older: &[Member]) -> Self {
        let known = |now: &Vec<Member>| {
            now.iter()
                .any(|one| older.iter().any(|member| member.id == one.id))
        };
        Self {
            now: self.now.clone().filter(known),
            ..self.clone()
        }
    }

    /// Everybody of `older`, every account the older data holds, who does not belong in the
    /// household, `opens` saying which of them that data opens without a password. Where no
    /// account the service held before is one of them by its identity, it had been set up anew
    /// since, and what it said of who is in it tells nothing of them.
    pub(crate) fn among<'a>(&self, older: &'a [Member], opens: &Openings) -> Among<'a> {
        let telling = self.telling(older);
        let mut out: Vec<_> = older
            .iter()
            .filter_map(|member| Some((member, telling.out(member, opens)?)))
            .collect();
        let last = last_administering(older, &out);
        out.retain(|(one, _)| last.is_none_or(|last| last.id != one.id));
        let only = {
            let mut left = older
                .iter()
                .filter(|one| administers(one) && !is_among(&out, one));
            left.next().filter(|_| left.next().is_none())
        };
        let stays = |one: &Member| is_own(one) || only.is_some_and(|only| only.id == one.id);
        let outside = |one: &Member| {
            let by = opens.outside(one)?;
            let now = telling.found(one)?;
            (telling.opens.outside(now) == Some(by)).then(|| by.to_owned())
        };
        let is_bare = |one: &&Member| {
            !one.access.disabled && opens.asks(one) != Ok(true) && outside(one).is_none()
        };
        let had = |one: &Member| telling.opens.asks(telling.found(one)?).ok();
        let had_none = |one: &&Member| opens.asks(one) == Ok(false) && had(one) == Some(false);
        let is_unsure = |one: &&Member| {
            telling.now.is_some() && opens.asks(one) == Ok(true) && had(one).is_none()
        };
        let kept: Vec<&Member> = older
            .iter()
            .filter(|one| !one.access.disabled && !is_among(&out, one))
            .collect();
        let unsure = kept.iter().copied().filter(is_unsure).collect();
        let is_open = |one: &&Member| opens.opened(one) && !stays(one);
        let open = kept.iter().copied().filter(is_open).collect();
        let by_others = kept.iter().filter_map(|one| Some((*one, outside(one)?)));
        let by_others = by_others.collect();
        let staying = older.iter().filter(is_bare).filter(|one| stays(one));
        let (bare, unlocked) = staying.partition(had_none);
        Among {
            out,
            last,
            bare,
            unlocked,
            unsure,
            open,
            outside: by_others,
            is_told: telling.now.is_some(),
        }
    }

    /// Why `member` of the older data does not belong in the household as that data holds them,
    /// where they do not: never the account lemonfiber signs in with. Where only one of the two
    /// has a password on it, they do not either, nor where the older data's could not be told, or
    /// where the older data alone holds them switched off, which may be how it was locked.
    fn out(&self, member: &Member, opens: &Openings) -> Option<Out> {
        if is_own(member) {
            return None;
        }
        let is_off = member.access.disabled;
        match self.now.is_some().then(|| self.found(member)) {
            _ if self.barred.contains(&member.id) => Some(Out::Gone),
            Some(Some(now)) if now.access.disabled => Some(Out::Off),
            Some(Some(_)) if is_off => Some(Out::Shut),
            Some(Some(now)) => self.unlike(now, opens.asks(member)),
            _ if self.removed.contains(&member.id) => Some(Out::Removed),
            Some(None) => Some(Out::Gone),
            None if is_off => Some(Out::Off),
            None => match opens.asks(member) {
                Ok(true) => None,
                Ok(false) => Some(Out::Open),
                Err(why) => Some(Out::Untold(why.clone())),
            },
        }
    }

    /// `member` as the service said they are now, where it named them.
    fn found(&self, member: &Member) -> Option<&Member> {
        let now = self.now.as_ref()?;
        now.iter().find(|one| one.id == member.id)
    }

    /// Why somebody who may be in the household as `now` says does not belong in it as the
    /// older data holds them, `asks` being whether that data asks them for a password.
    fn unlike(&self, now: &Member, asks: Result<bool, &Untried>) -> Option<Out> {
        match (asks, self.opens.asks(now)) {
            (Err(Untried::Outside { by }), Err(Untried::Outside { by: now })) if by == now => None,
            (Err(why), _) => Some(Out::Untold(why.clone())),
            (Ok(false), Ok(false)) | (Ok(true), Ok(true) | Err(_)) => None,
            (Ok(false), _) => Some(Out::Open),
            (Ok(true), Ok(false)) => Some(Out::Reset),
        }
    }
}

/// Whether `member` is the account lemonfiber signs in with.
pub(crate) fn is_own(member: &Member) -> bool {
    member.access.administrator && member.name.eq_ignore_ascii_case(MEDIA_SERVER_ADMIN_USER)
}

/// Whether `member` administers the service, switched on.
fn administers(member: &Member) -> bool {
    member.access.administrator && !member.access.disabled
}

/// Whether `member` is one of `out`.
fn is_among(out: &[(&Member, Out)], member: &Member) -> bool {
    out.iter().any(|(gone, _)| gone.id == member.id)
}

/// Whoever of `out` has to stay for one of `older` to be left who administers the service:
/// nobody where another does, and somebody lemonfiber removed only where nobody else is.
fn last_administering<'a>(older: &[Member], out: &[(&'a Member, Out)]) -> Option<&'a Member> {
    if older
        .iter()
        .any(|one| administers(one) && !is_among(out, one))
    {
        return None;
    }
    out.iter()
        .filter(|(one, _)| administers(one))
        .min_by_key(|(_, why)| match why {
            Out::Off | Out::Shut => 0,
            Out::Gone => 1,
            Out::Reset => 2,
            Out::Open => 3,
            Out::Untold(_) => 4,
            Out::Removed => 5,
        })
        .map(|(one, _)| *one)
}

/// What is said beside it where `member` administered `plugin`, whose account is switched off.
fn role_lost(member: &Member, plugin: &str) -> String {
    if !member.access.administrator {
        return String::new();
    }
    format!(
        ". They administered {plugin} and come back as a member: make them administrator again \
         in {plugin} once they have chosen a new password, and not before, since reissue takes \
         no administrator"
    )
}

/// Whether `placed` answers for the household's accounts.
fn answers_for_accounts(placed: &Placed) -> bool {
    placed.provides.iter().any(|one| one == source::CAPABILITY)
}

/// Whether the service of `installed` that answers for the accounts is claimed against an account
/// its adapter signs in as itself: nobody signs in to it as lemonfiber.
pub(crate) fn is_claimed(installed: &Installed) -> bool {
    let mut services = installed.services.iter();
    let answering = services.find(|placed| answers_for_accounts(placed));
    answering.is_some_and(|one| {
        lemonfiber_contract::speaks(&one.speaks, claim::CAPABILITY, claim::MAJOR)
    })
}

/// Whether the data of a service of `installed` holds the household's accounts.
pub(crate) fn holds_accounts(installed: &Installed) -> bool {
    let mut services = installed.services.iter();
    services.any(|placed| answers_for_accounts(placed) && placed.fields.accounts_at.is_none())
}

/// The host outside the stack that holds the accounts `installed` answers for, where its own
/// data does not.
pub(crate) fn held_elsewhere(installed: &Installed) -> Option<&str> {
    let mut services = installed.services.iter();
    let answering = services.find(|placed| answers_for_accounts(placed))?;
    answering.fields.accounts_at.as_deref()
}

/// What is said of `plugin`, whose accounts `host` holds, where its own older data comes back.
pub(crate) fn elsewhere(plugin: &str, host: &str) -> Noted {
    Noted {
        target: plugin.to_owned(),
        because: format!(
            "the household's accounts are held at {host}, so they stay as they are and nobody \
             is kept out. {plugin} itself is signed in there as it was when that data was \
             copied: signing in again on {plugin}'s own page changes that, and an older \
             sign-in that must not count any more has to be revoked at {host}, which this does \
             not do"
        ),
    }
}

/// What is said of `member`, whose account in `plugin` is switched off since they were not in
/// the household when `came` brought the older data back, with the one step that switches it
/// on again.
pub(crate) fn switched_off(member: &Member, plugin: &str, came: &str) -> Noted {
    let (name, role) = (&member.name, role_lost(member, plugin));
    Noted {
        target: name.clone(),
        because: format!(
            "they were not in the household any more when {came}, and the data that came back \
             holds their account, so it is switched off. Where that is a mistake, run \
             lemonfiber reissue {name} to switch it on again with everything in it, and they \
             choose a new password. Switching it on in {plugin} itself lets the password they \
             had then open it again{role}"
        ),
    }
}

/// What is said of `member`, whose account in `plugin` the older data that `came` brought back
/// holds switched off, with the step that switches it on.
pub(crate) fn came_shut(member: &Member, plugin: &str, came: &str) -> Noted {
    let (name, role) = (&member.name, role_lost(member, plugin));
    Noted {
        target: name.clone(),
        because: format!(
            "when {came}, their account in {plugin} came back switched off, as it was when that \
             data was copied, so it stays off. Run lemonfiber reissue {name} to switch it on \
             again with everything in it, and they choose a new password. Switching it on in \
             {plugin} itself lets the password they had then open it again{role}"
        ),
    }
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

/// What is said of `member`, whose account in `plugin` is switched off since the older data
/// that `came` brought back holds it without a password, with the step that switches it on.
pub(crate) fn came_open(member: &Member, plugin: &str, came: &str) -> Noted {
    let (name, role) = (&member.name, role_lost(member, plugin));
    Noted {
        target: name.clone(),
        because: format!(
            "when {came}, their account in {plugin} came back without a password, as it was \
             before they chose one, and anybody who knows the name could have signed in, so it \
             is switched off. Run lemonfiber reissue {name} to switch it on again with \
             everything in it, and they choose a new password. Switching it on in {plugin} \
             itself lets anybody in who knows the name{role}"
        ),
    }
}

/// What is said of `member`, whose account in `plugin` is switched off since it could not be
/// told, for `why`, whether the older data that `came` brought back asks a password of them.
pub(crate) fn came_untold(member: &Member, plugin: &str, came: &str, why: &Untried) -> Noted {
    let name = &member.name;
    let on_again = match why {
        Untried::Outside { by } => {
            let role = if member.access.administrator {
                format!(
                    ". They administered {plugin} and come back as a member: make them \
                     administrator again in {plugin} once that is so"
                )
            } else {
                String::new()
            };
            format!(
                "Look at {by} whether {name} may still sign in, and only then switch it on in \
                 {plugin} itself: there is no password of it here to end{role}"
            )
        }
        _ => format!(
            "Run lemonfiber reissue {name} to switch it on again with everything in it, and they \
             choose a new password. Switching it on in {plugin} itself lets the password it came \
             back with open it again, or anybody in who knows the name where it has none{}",
            role_lost(member, plugin)
        ),
    };
    Noted {
        target: name.clone(),
        because: format!(
            "when {came}, whether their account in {plugin} came back with a password could \
             not be told ({why}), so it is switched off. {on_again}"
        ),
    }
}

/// What is said of `member`, who stays in `plugin` with the password the older data that `came`
/// brought back holds, of whom could not be told whether it was taken off since.
pub(crate) fn left_unsure(member: &Member, plugin: &str, came: &str) -> Noted {
    let name = &member.name;
    Noted {
        target: name.clone(),
        because: format!(
            "whether the password of their account in {plugin} was taken off before {came} \
             could not be told, so the one that account came back with may be an older one. \
             Where it must not count any more, run lemonfiber reissue {name}"
        ),
    }
}

/// What is said of `member`, whose account in `plugin` opens without a password, as before.
pub(crate) fn left_open(member: &Member, plugin: &str) -> Noted {
    let name = &member.name;
    Noted {
        target: name.clone(),
        because: format!(
            "their account in {plugin} opens without a password, as before, so anybody who \
             knows the name can sign in: run lemonfiber reissue {name}, and they choose one"
        ),
    }
}

/// What is said of `member`, whose sign-in to `plugin` the outside service `by` answers, when
/// `came` brought the older data back.
pub(crate) fn left_outside(member: &Member, plugin: &str, came: &str, by: &str) -> Noted {
    let name = &member.name;
    Noted {
        target: name.clone(),
        because: format!(
            "{by} answers their sign-in to {plugin}, so whether their account asks for a \
             password could not be told when {came}. It stays as it is: look there whether \
             {name} may still sign in"
        ),
    }
}

/// What is said of `member`, whose account in `plugin` is switched off since the older data
/// that `came` brought back holds the password that was taken off it.
pub(crate) fn came_back_reset(member: &Member, plugin: &str, came: &str) -> Noted {
    let (name, role) = (&member.name, role_lost(member, plugin));
    Noted {
        target: name.clone(),
        because: format!(
            "when {came}, their account in {plugin} came back with the password that had been \
             taken off it since, so it is switched off and that password opens nothing. Run \
             lemonfiber reissue {name} to switch it on again with everything in it, and they \
             choose a new password. Switching it on in {plugin} itself lets that password open \
             it again{role}"
        ),
    }
}

/// What is said of `member`, who administers `plugin` without a password, as they did before.
pub(crate) fn left_bare(member: &Member, plugin: &str) -> Noted {
    Noted {
        target: member.name.clone(),
        because: format!(
            "their account administers {plugin} and has no password, as before, so anybody who \
             knows the name can sign in: set one on it in {plugin}"
        ),
    }
}

/// Why nobody but this machine may reach `plugin` yet: `unlocked` administer it, and came back
/// without the password they had.
pub(crate) fn unlocked(unlocked: &[&Member], plugin: &str) -> String {
    let names: Vec<&str> = unlocked.iter().map(|one| one.name.as_str()).collect();
    format!(
        "{} administers {plugin} and came back without a password, or lemonfiber could not tell, \
         so anybody who knows that name could manage it",
        names.join(", ")
    )
}

/// What is said of `member`, whose account stays on as the last that administers `plugin`
/// when `came` brought the older data back.
pub(crate) fn left_on(member: &Member, plugin: &str, came: &str) -> Noted {
    Noted {
        target: member.name.clone(),
        because: format!(
            "their account would have been kept out when {came}, and it is the last that \
             administers {plugin}, so it stays on. To keep them out, let somebody else \
             administer {plugin}, then switch it off there"
        ),
    }
}

/// The service that holds the accounts, with who it holds, where it answers now.
pub(crate) async fn household(
    ctx: &Ctx,
    manifest: &Manifest,
) -> Option<(Arc<dyn source::Fills>, Vec<Member>)> {
    let server = super::targets::identity(ctx, manifest).await?;
    let all = server.household().await.ok()?;
    Some((server, all))
}

#[cfg(test)]
mod tests;
