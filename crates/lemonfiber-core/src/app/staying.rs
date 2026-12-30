//! Who was in the household before older data of it comes back, and who of that data was not:
//! what the service holding the accounts said while it still ran, and whoever lemonfiber
//! noted as removed.

use std::sync::Arc;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;
use serde::{Deserialize, Serialize};

use super::putting_back::Noted;
use super::Ctx;
use crate::config::MEDIA_SERVER_ADMIN_USER;
use crate::plugin::{Installed, Placed};
use crate::ports::service::Member;

/// Who was in the household before older data of it comes back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Staying {
    /// Everybody in it, where the service that holds the accounts said.
    pub(crate) now: Option<Vec<Member>>,
    /// Everybody noted as removed since that data was copied, by identity.
    pub(crate) removed: Vec<String>,
}

/// What somebody of the older data was before it came back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// In it, and administering the service in the older data alone.
    Demoted,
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
        Self { now, removed }
    }

    /// Everybody of `older`, every account the older data holds, who does not belong in the
    /// household. Where no account the service held before is one of them by its identity, it
    /// had been set up anew since, and what it said of who is in it tells nothing of them.
    pub(crate) fn among<'a>(&self, older: &'a [Member]) -> Among<'a> {
        let known = |now: &Vec<Member>| {
            now.iter()
                .any(|one| older.iter().any(|member| member.id == one.id))
        };
        let telling = Self {
            now: self.now.clone().filter(known),
            removed: self.removed.clone(),
        };
        let mut out: Vec<_> = older
            .iter()
            .filter_map(|member| Some((member, telling.out(member)?)))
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
        let is_bare = |one: &&Member| !one.claimed && !one.access.disabled;
        let had_none = |one: &&Member| {
            let now = telling.now.as_ref();
            let now = now.and_then(|all| all.iter().find(|now| now.id == one.id));
            now.is_some_and(|now| !now.claimed)
        };
        let staying = older.iter().filter(is_bare).filter(|one| stays(one));
        let (bare, unlocked) = staying.partition(had_none);
        Among {
            out,
            last,
            bare,
            unlocked,
            is_told: telling.now.is_some(),
        }
    }

    /// Whether `member` of the older data administers the service there and is in the household
    /// without that role now.
    pub(crate) fn ended_role(&self, member: &Member) -> bool {
        let mut now = self.now.iter().flatten();
        member.access.administrator
            && now.any(|one| one.id == member.id && !one.access.administrator)
    }

    /// `member` of the older data as they are named: no administrator where that role was taken
    /// from them since, so nobody is told to give it back.
    pub(crate) fn without_ended_role(&self, member: &Member) -> Member {
        let mut named = member.clone();
        named.access.administrator &= !self.ended_role(member);
        named
    }

    /// Why `member` of the older data does not belong in the household as that data holds them,
    /// where they do not: never the account lemonfiber signs in with. Where only one of the two
    /// has a password on it, they do not either, nor where the older data alone holds them
    /// switched off, which may be how it was locked, nor where it alone has them administer it.
    fn out(&self, member: &Member) -> Option<Out> {
        if is_own(member) {
            return None;
        }
        let now = self.now.as_ref().map(|all| {
            let found = all.iter().find(|one| one.id == member.id);
            found.map(|one| (one.access.disabled, one.claimed))
        });
        let is_off = member.access.disabled;
        match now {
            Some(Some((true, _))) => Some(Out::Off),
            Some(Some((false, _))) if is_off => Some(Out::Shut),
            Some(Some((_, true))) if !member.claimed => Some(Out::Open),
            Some(Some((_, false))) if member.claimed => Some(Out::Reset),
            Some(Some(_)) if self.ended_role(member) => Some(Out::Demoted),
            Some(Some(_)) => None,
            _ if self.removed.contains(&member.id) => Some(Out::Removed),
            Some(None) => Some(Out::Gone),
            None if is_off => Some(Out::Off),
            None if !member.claimed => Some(Out::Open),
            None => None,
        }
    }
}

/// What is said of `member`, who administers `plugin` in the older data alone and is switched off,
/// which is the one way the adapter takes that role, with what lets them in and gives it again.
pub(crate) fn role_ended(member: &Member, plugin: &str) -> Noted {
    let name = &member.name;
    Noted {
        target: name.clone(),
        because: format!(
            "their account administered {plugin} in the data that came back, a role taken from \
             them since, so it was taken again. {plugin} loses it only by switching the account \
             off, so it is switched off too. Run lemonfiber reissue {name} to switch it on again \
             as a member's with everything in it, and they choose a new password. Where they are \
             to administer {plugin} all the same, {plugin} itself can give the role again after \
             that"
        ),
    }
}

/// Whether `member` is the account lemonfiber signs in with.
fn is_own(member: &Member) -> bool {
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
    [
        Out::Demoted,
        Out::Off,
        Out::Gone,
        Out::Reset,
        Out::Open,
        Out::Removed,
    ]
    .into_iter()
    .find_map(|why| {
        out.iter()
            .find(|(one, said)| *said == why && administers(one))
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
        "{} administers {plugin} and came back without a password, so anybody who knows that \
         name could manage it",
        names.join(", ")
    )
}

/// Whether the service that holds the accounts does not open the account lemonfiber signs in
/// with to the password held for it: not where it did not say, nor where none is held.
pub(crate) async fn own_refused(ctx: &Ctx, manifest: &Manifest) -> bool {
    let held = super::targets::hosted(ctx, manifest)
        .and_then(|server| super::targets::recorded_secret(ctx, &server.setting))
        .filter(|held| !held.is_empty());
    let server = super::targets::identity(ctx, manifest).await;
    let Some((server, password)) = server.zip(held) else {
        return false;
    };
    let opened = server.whoever(MEDIA_SERVER_ADMIN_USER, &password, crate::PRODUCT);
    matches!(opened.await, Ok(None))
}

/// Why the older data of `plugin` tells nobody who is in it: [`own_refused`] of it.
pub(crate) fn own_shut_out(plugin: &str) -> String {
    format!(
        "the account {MEDIA_SERVER_ADMIN_USER}, which lemonfiber signs in to {plugin} with, does \
         not open in the older data with the password lemonfiber holds for it: it may have had \
         another then, or none, or have been switched off. So nobody can tell who is in that \
         data, or keep anybody out of it. The password of {MEDIA_SERVER_ADMIN_USER} is set in \
         {plugin} itself, in the data it has now and never in the older data, so undoing this \
         update again ends the same way"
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
