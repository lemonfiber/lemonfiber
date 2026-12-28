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
    /// In it, with their account switched off.
    Off,
    /// In it, as far as can be told, and without a password in the older data alone: anybody
    /// who knows their name would sign in.
    Open,
    /// In it, and with a password in the older data that was taken off since.
    Reset,
}

/// Everybody of the older data who does not belong in the household.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Among<'a> {
    /// Each of them, with why.
    pub(crate) out: Vec<(&'a Member, Out)>,
    /// Who does not either, and stays as the last who administers that service.
    pub(crate) last: Option<&'a Member>,
    /// Each who stays whatever is said of them, and whom the older data holds without a password.
    pub(crate) bare: Vec<&'a Member>,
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
        let stays = |one: &Member| is_own(one) || last.is_some_and(|last| last.id == one.id);
        let is_bare = |one: &&Member| !one.claimed && !one.access.disabled;
        let bare = older.iter().filter(is_bare).filter(|one| stays(one));
        Among {
            out,
            last,
            bare: bare.collect(),
            is_told: telling.now.is_some(),
        }
    }

    /// Why `member` of the older data does not belong in the household as that data holds them,
    /// where they do not: never the account lemonfiber signs in with, nor one the older data
    /// holds switched off. Where only one of the two has a password on it, they do not either.
    fn out(&self, member: &Member) -> Option<Out> {
        if is_own(member) {
            return None;
        }
        let now = self.now.as_ref().map(|all| {
            let found = all.iter().find(|one| one.id == member.id);
            found.map(|one| (one.access.disabled, one.claimed))
        });
        let is_open = !member.claimed && !member.access.disabled;
        match now {
            Some(Some((true, _))) if !member.access.disabled => Some(Out::Off),
            Some(Some((_, true))) if is_open => Some(Out::Open),
            Some(Some((false, false))) if member.claimed && !member.access.disabled => {
                Some(Out::Reset)
            }
            Some(Some(_)) => None,
            _ if self.removed.contains(&member.id) => Some(Out::Removed),
            Some(None) if !member.access.disabled => Some(Out::Gone),
            None if is_open => Some(Out::Open),
            _ => None,
        }
    }
}

/// Whether `member` is the account lemonfiber signs in with.
fn is_own(member: &Member) -> bool {
    member.access.administrator && member.name.eq_ignore_ascii_case(MEDIA_SERVER_ADMIN_USER)
}

/// Whoever of `out` has to stay for one of `older` to be left who administers the service:
/// nobody where another does, and somebody lemonfiber removed only where nobody else is.
fn last_administering<'a>(older: &[Member], out: &[(&'a Member, Out)]) -> Option<&'a Member> {
    let administers = |one: &Member| one.access.administrator && !one.access.disabled;
    let leaves = |one: &Member| out.iter().any(|(gone, _)| gone.id == one.id);
    if older.iter().any(|one| administers(one) && !leaves(one)) {
        return None;
    }
    [Out::Off, Out::Gone, Out::Reset, Out::Open, Out::Removed]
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
        ". They administered {plugin} and come back as a member, so make them administrator \
         again in {plugin}"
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
             choose a new password{role}"
        ),
    }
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
             everything in it, and they choose a new password{role}"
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
             choose a new password{role}"
        ),
    }
}

/// What is said of `member`, whose account in `plugin` is on without a password since `came`
/// brought the older data back, as one that is never switched off.
pub(crate) fn left_bare(member: &Member, plugin: &str, came: &str) -> Noted {
    Noted {
        target: member.name.clone(),
        because: format!(
            "when {came}, their account came back without a password. It administers {plugin} \
             and is never switched off, so set a password on it in {plugin} at once: anybody \
             who knows the name can sign in"
        ),
    }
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
