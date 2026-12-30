//! What the last restore did with the household's accounts, kept so it can be read after the
//! answer is gone, for as long as somebody named in it is not back.

use lemonfiber_contract::capabilities::identity::source;
use serde::{Deserialize, Serialize};

use super::{coming, loaded, stuck_in};
use crate::app::staying::alone::Kept;
use crate::app::{record, Ctx};
use crate::instant::Instant;
use crate::model::{HouseholdAfterRestore, KeptOut, KeptOutHow, RoleEnded};
use crate::ports::service::Member;

/// What it came to, as it is written down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Last {
    /// When it was.
    at: Instant,
    /// Each account kept out, by the media server's id for it.
    kept_out: Vec<(String, KeptOut)>,
    /// Each who has to be invited again, by name.
    invite_again: Vec<String>,
    /// Each whose role of administrator did not come back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    role_ended: Vec<RoleEnded>,
    /// What could not be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    untold: Option<String>,
    /// Each whose older password works again, by the media server's id for it and by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    older: Vec<(String, String)>,
    /// What could not be told of that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    older_untold: Option<String>,
}

/// Write down what `kept` came to, `out` being everybody kept out and `role_ended` each without the
/// role they had, in place of what an earlier restore did.
pub(super) fn kept(
    ctx: &Ctx,
    (kept, at): (&Kept, Instant),
    (out, role_ended): (Vec<(String, KeptOut)>, Vec<RoleEnded>),
    untold: Option<String>,
) {
    let Some(path) = ctx
        .archives
        .as_ref()
        .map(|held| held.paths.household_restored())
    else {
        return;
    };
    let last = Last {
        at,
        kept_out: out,
        invite_again: kept.joined.iter().map(|one| one.name.clone()).collect(),
        role_ended,
        untold,
        older: kept
            .older
            .whose
            .iter()
            .map(|one| (one.id.clone(), one.name.clone()))
            .collect(),
        older_untold: kept.older.untold.clone(),
    };
    let _ = std::fs::remove_file(&path);
    let _ = record::keep(Some(&path), &Some(last));
}

/// What the last restore left for the household to be read, `members` being who the media server
/// holds now, where it answers: who of it is still out or not back, who could not be kept out,
/// and, for as long as the operator has not said yes to them, who comes back.
pub(crate) fn reading(ctx: &Ctx, members: Option<&[Member]>) -> Option<HouseholdAfterRestore> {
    let owed = loaded(ctx).ok().flatten();
    let stood = standing(ctx, members);
    let stood = stood.filter(|one| owed.as_ref().is_none_or(|owed| owed.at == one.at));
    let mut read = match (stood, &owed) {
        (Some(stood), _) => stood,
        (None, Some(owed)) => HouseholdAfterRestore {
            at: owed.at,
            kept_out: Vec::new(),
            invite_again: Vec::new(),
            role_ended: Vec::new(),
            untold: owed.untold.clone(),
            older_password: Vec::new(),
            older_password_untold: None,
            back: Vec::new(),
            stuck: Vec::new(),
        },
        (None, None) => return None,
    };
    if let Some(owed) = owed {
        read.stuck = stuck_in(&owed.stuck);
        if members.is_none() {
            read.back = coming(&owed.back);
        }
    }
    Some(read)
}

/// [`reading`] of `members`, as `server` holds them now, without whoever chose another password
/// since the restore: theirs is no older one any more.
pub(crate) async fn told(
    ctx: &Ctx,
    server: &dyn source::Fills,
    members: &[Member],
) -> Option<HouseholdAfterRestore> {
    let mut read = reading(ctx, Some(members))?;
    if read.older_password.is_empty() {
        return Some(read);
    }
    let changed = server.passwords_changed(read.at).await;
    let changed = changed.map(|said| said.changed).unwrap_or_default();
    let is_renewed = |name: &String| {
        let mut theirs = members.iter().filter(|one| one.name == *name);
        theirs.any(|one| changed.iter().any(|renewed| renewed.member == one.id))
    };
    read.older_password.retain(|name| !is_renewed(name));
    (!read.is_over()).then_some(read)
}

/// What of it still stands, `members` being who the media server holds now, or all of it where
/// that is not known: nothing once everybody named is switched on or invited again and nothing was untold.
fn standing(ctx: &Ctx, members: Option<&[Member]>) -> Option<HouseholdAfterRestore> {
    let at = ctx.archives.as_ref()?.paths.household_restored();
    let last = record::read::<Option<Last>>(Some(&at)).ok().flatten()?;
    let is_here = |name: &str| {
        let mut members = members.unwrap_or_default().iter();
        members.any(|one| one.name.eq_ignore_ascii_case(name) && !one.access.disabled)
    };
    let is_out = |(id, one): &(String, KeptOut)| match one.how {
        KeptOutHow::Removed => !is_here(&one.name),
        KeptOutHow::SwitchedOff => {
            let is_off = |all: &[Member]| {
                let mut accounts = all.iter();
                accounts.any(|account| account.id == *id && account.access.disabled)
            };
            members.is_none_or(is_off)
        }
    };
    let kept_out: Vec<KeptOut> = last
        .kept_out
        .into_iter()
        .filter(is_out)
        .map(|(_, one)| one)
        .collect();
    let mut invite_again = last.invite_again;
    invite_again.retain(|name| !is_here(name));
    let has_one = |id: &str| {
        let has = |all: &[Member]| all.iter().any(|one| one.id == id && one.claimed);
        members.is_none_or(has)
    };
    let older = last.older.into_iter().filter(|(id, _)| has_one(id));
    let older_password: Vec<String> = older.map(|(_, name)| name).collect();
    let stands = HouseholdAfterRestore {
        at: last.at,
        kept_out,
        invite_again,
        role_ended: last.role_ended,
        untold: last.untold,
        older_password,
        older_password_untold: last.older_untold,
        back: Vec::new(),
        stuck: Vec::new(),
    };
    (!stands.is_over()).then_some(stands)
}

#[cfg(test)]
mod tests;
