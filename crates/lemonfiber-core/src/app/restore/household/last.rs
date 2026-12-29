//! What the last restore did with the household's accounts, kept so it can be read after the
//! answer is gone, for as long as somebody named in it is not back.

use serde::{Deserialize, Serialize};

use super::said;
use crate::app::staying::alone::Kept;
use crate::app::{record, Ctx};
use crate::instant::Instant;
use crate::model::{HouseholdAfterRestore, KeptOut, KeptOutHow};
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
    /// What could not be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    untold: Option<String>,
}

/// Write down what `kept` came to, in place of what an earlier restore did.
pub(super) fn kept(ctx: &Ctx, kept: &Kept, untold: Option<String>) {
    let Some(at) = ctx
        .archives
        .as_ref()
        .map(|held| held.paths.household_restored())
    else {
        return;
    };
    let last = Last {
        at: ctx.stamp(),
        kept_out: kept
            .out
            .iter()
            .map(|(who, out)| (who.id.clone(), said(&who.name, out)))
            .collect(),
        invite_again: kept.joined.iter().map(|one| one.name.clone()).collect(),
        untold,
    };
    let _ = std::fs::remove_file(&at);
    let _ = record::keep(Some(&at), &Some(last));
}

/// What of it still stands, `members` being who the media server holds now: nothing once
/// everybody named is switched on or invited again and nothing was untold.
pub(crate) fn standing(ctx: &Ctx, members: &[Member]) -> Option<HouseholdAfterRestore> {
    let at = ctx.archives.as_ref()?.paths.household_restored();
    let last = record::read::<Option<Last>>(Some(&at)).ok().flatten()?;
    let is_here = |name: &str| {
        let mut members = members.iter();
        members.any(|one| one.name.eq_ignore_ascii_case(name) && !one.access.disabled)
    };
    let is_out = |(id, one): &(String, KeptOut)| match one.how {
        KeptOutHow::Removed => !is_here(&one.name),
        KeptOutHow::SwitchedOff => {
            let account = members.iter().find(|member| member.id == *id);
            account.is_some_and(|account| account.access.disabled)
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
    if kept_out.is_empty() && invite_again.is_empty() && last.untold.is_none() {
        return None;
    }
    Some(HouseholdAfterRestore {
        at: last.at,
        kept_out,
        invite_again,
        untold: last.untold,
    })
}

#[cfg(test)]
mod tests;
