//! Somebody whose removal was begun and not finished: gone from the media server, and perhaps not
//! from the request service.
//!
//! Told by the media server's id for the account they had, never by the name alone: whoever is
//! invited under the same name since has another one.

use crate::accesses::{on_record, OnRecord};
use crate::app::Ctx;
use crate::error::codes::remove::HALF_REMOVED;
use crate::error::{Problem, Remedy};
use crate::ports::service::Member;

/// Everybody whose removal is unfinished, `household` being whom the media server holds now, or
/// why that is not known.
pub(crate) fn unfinished(ctx: &Ctx, household: &[Member]) -> Result<Vec<Member>, Box<Problem>> {
    let held = match on_record(ctx) {
        OnRecord::Read(held) => held,
        OnRecord::Missing => return Ok(Vec::new()),
        OnRecord::Unreadable(problem) => return Err(problem),
    };
    let gone = held.accounts.into_iter().filter(|(id, access)| {
        access.removing.is_some() && !household.iter().any(|member| member.id == *id)
    });
    Ok(gone
        .map(|(id, access)| Member {
            id,
            name: access.name,
            ..Member::default()
        })
        .collect())
}

/// Whoever `asked` names among them, by the name they had or by the id of the account they had.
pub(crate) fn asked_for(ctx: &Ctx, household: &[Member], asked: &str) -> Option<Member> {
    let gone = unfinished(ctx, household).unwrap_or_default();
    let named = asked.to_lowercase();
    let by_id = gone.iter().find(|one| one.id == asked);
    let by_name = || gone.iter().find(|one| one.name.to_lowercase() == named);
    by_id.or_else(by_name).cloned()
}

/// The command that finishes the removal of `gone`: by their name, or by the id of the account
/// they had where somebody in `household` has that name now.
pub(crate) fn finishing(gone: &Member, household: &[Member]) -> String {
    let name = gone.name.to_lowercase();
    let taken = household.iter().any(|one| one.name.to_lowercase() == name);
    crate::commands::remove(if taken { &gone.id } else { &gone.name })
}

/// What the operator is told of `gone`, `household` being whom the media server holds now.
pub(crate) fn told(gone: &Member, household: &[Member]) -> Problem {
    Problem::new(
        HALF_REMOVED,
        format!("taking {} out of the household was not finished", gone.name),
        "The media server no longer holds their account. The request service may still hold one, \
         with what they asked for.",
        Remedy::new("Finish it").with_detail(finishing(gone, household)),
    )
}

#[cfg(test)]
mod tests;
