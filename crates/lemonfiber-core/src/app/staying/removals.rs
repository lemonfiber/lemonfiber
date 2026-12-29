//! Whom lemonfiber took out of the household and when, noted on this machine alone: in no
//! backup and no support bundle, and replaced by no restore, so older data of the household
//! coming back is told whom to keep out.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::app::{record, Ctx};
use crate::error::Problem;
use crate::instant::Instant;
use crate::ports::service::Member;

/// Everybody taken out since the note was begun.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Removals {
    /// When it was begun: whoever left before that is not in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    began: Option<Instant>,
    /// Each who was, oldest first.
    who: Vec<Removal>,
}

/// One who was taken out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Removal {
    /// The media server's id for their account.
    pub(crate) id: String,
    /// The name it had.
    pub(crate) name: String,
    /// When.
    pub(crate) at: Instant,
}

/// Where it is kept, on a run that keeps archives.
fn at(ctx: &Ctx) -> Option<PathBuf> {
    Some(ctx.archives.as_ref()?.paths.removed())
}

/// The note as it stands.
///
/// # Errors
///
/// Where it is there and cannot be read, which is never taken for nobody having left.
pub(crate) fn noted(ctx: &Ctx) -> Result<Removals, Box<Problem>> {
    record::read(at(ctx).as_deref())
}

/// Begin the note where there is none, so whatever is copied from here on is told of everybody
/// taken out after it. One that cannot be begun is told of as missing where it is asked for.
pub(crate) fn begun(ctx: &Ctx) {
    let _ = changed(ctx, |_| {});
}

/// Note that `member` is taken out now, before they are: what is said where they could not be.
pub(crate) fn leaving(ctx: &Ctx, member: &Member) -> Option<String> {
    let removal = Removal {
        id: member.id.clone(),
        name: member.name.clone(),
        at: ctx.stamp(),
    };
    let unnoted = changed(ctx, |held| {
        held.who.retain(|one| one.id != removal.id);
        held.who.push(removal.clone());
    });
    unnoted.err().map(|why| {
        format!(
            "they could not be noted as removed ({}), so restoring a backup made before now lets \
             them in again where the media server cannot say who is in the household",
            why.summary
        )
    })
}

/// Note that the member known as `id` was not taken out after all.
pub(crate) fn stays(ctx: &Ctx, id: &str) {
    let _ = changed(ctx, |held| held.who.retain(|one| one.id != id));
}

/// Write `change` into the note, begun now where there was none. Nothing is written on a run
/// that keeps no archives, or that only rehearses.
fn changed(ctx: &Ctx, change: impl Fn(&mut Removals)) -> Result<(), Box<Problem>> {
    let Some(at) = at(ctx).filter(|_| !ctx.dry_run) else {
        return Ok(());
    };
    let mut held: Removals = record::read(Some(&at))?;
    held.began = held.began.or_else(|| Some(ctx.stamp()));
    change(&mut held);
    record::keep(Some(&at), &held)
}

impl Removals {
    /// Each who was taken out since `copied`, one at that very moment counted as since.
    pub(crate) fn since(&self, copied: Instant) -> impl Iterator<Item = &Removal> {
        self.who.iter().filter(move |one| one.at >= copied)
    }

    /// Whether it names everybody taken out since `copied`.
    pub(crate) fn reaches(&self, copied: Instant) -> bool {
        self.began.is_some_and(|began| began <= copied)
    }
}

#[cfg(test)]
mod tests;
