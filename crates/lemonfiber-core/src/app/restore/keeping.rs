//! The backup a restore makes first of what it replaces, or the operator's word that it goes on
//! without one.

use std::path::Path;

use crate::app::Ctx;
use crate::backup::run::first_of;
use crate::backup::{Grounds, Scope};
use crate::error::codes::backup::NOTHING_TO_KEEP;
use crate::error::codes::restore::NOT_BACKED_UP;
use crate::error::{Problem, Remedy, State};
use crate::model::{KeepsFirst, Unbacked};

use super::awaiting;

/// What a restore does first, said before it begins.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Foretold {
    /// The backup it makes, where there is something to keep.
    pub(super) keeps_first: Option<KeepsFirst>,
    /// Why it cannot make one, where it cannot.
    pub(super) unbacked: Option<Unbacked>,
}

/// What a restore of `scope` from the archive at `path`, holding files of `services`, does first,
/// with nothing written. The archive itself counts as the least the restore takes beside it.
pub(super) async fn foretold(
    ctx: &Ctx,
    path: &Path,
    scope: &Scope,
    services: &[String],
) -> Foretold {
    let rehearsing = ctx.clone().rehearsing();
    let beside = std::fs::metadata(path).map_or(0, |held| held.len());
    match first_of(&rehearsing, scope, (path, beside)).await {
        Ok(would) => Foretold {
            keeps_first: Some(KeepsFirst {
                bytes: would.pace.moved,
                protects: awaiting::protected_for(ctx, services),
            }),
            unbacked: None,
        },
        Err(refused) if refused.code == NOTHING_TO_KEEP => Foretold::default(),
        Err(refused) => Foretold {
            keeps_first: None,
            unbacked: Some(unbacked(ctx, scope, &refused)),
        },
    }
}

/// What became of the backup of what a restore replaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum First {
    /// It was made, under this name.
    Made(String),
    /// Nothing was there to keep.
    Nothing,
    /// It could not be made, and the operator agreed to go on without it.
    Without,
}

impl First {
    /// The name of the backup, where one was made.
    pub(super) fn name(&self) -> Option<&str> {
        match self {
            Self::Made(name) => Some(name),
            Self::Nothing | Self::Without => None,
        }
    }
}

/// Make the backup of what a restore of `scope` from the archive at `path` replaces, and answer
/// what became of it. Where it cannot be made, the restore goes on where `without` is the
/// operator's word for that very reason and loss.
///
/// # Errors
///
/// Returns the refusal where it could not be made and that was not agreed to.
pub(super) async fn kept(
    ctx: &Ctx,
    path: &Path,
    scope: &Scope,
    without: Option<&str>,
) -> Result<First, Box<Problem>> {
    let refused = match first_of(ctx, scope, (path, 0)).await {
        Ok(made) => {
            let name = made.path.file_name().unwrap_or_default();
            return Ok(First::Made(name.to_string_lossy().into_owned()));
        }
        Err(refused) if refused.code == NOTHING_TO_KEEP => return Ok(First::Nothing),
        Err(refused) => refused,
    };
    let unbacked = unbacked(ctx, scope, &refused);
    if without == Some(unbacked.agreement.as_str()) {
        return Ok(First::Without);
    }
    Err(Box::new(not_backed_up(&unbacked)))
}

/// What a restore of `scope` replaces for good where no backup is made first.
fn lost(ctx: &Ctx, scope: &Scope) -> Vec<String> {
    match (scope, &ctx.archives) {
        (Scope::Service { name }, _) => vec![name.clone()],
        (_, Some(archives)) => Grounds::of(ctx, &archives.paths)
            .standing()
            .into_iter()
            .chain(["lemonfiber's own settings, passwords and records".to_owned()])
            .collect(),
        (_, None) => Vec::new(),
    }
}

/// What going on without the backup of `scope` that was `refused` comes to.
fn unbacked(ctx: &Ctx, scope: &Scope, refused: &Problem) -> Unbacked {
    let loses = lost(ctx, scope);
    let mut words = vec![refused.code.to_string()];
    words.extend(loses.clone());
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let detail = refused.detail.as_ref();
    let detail = detail.map_or_else(String::new, |detail| format!(": {detail}"));
    Unbacked {
        why: format!("{}{detail}", refused.summary),
        agreement: crate::agreement::over(&words),
        loses,
    }
}

/// The refusal of a restore that cannot first back up what it replaces, as `unbacked` says.
fn not_backed_up(unbacked: &Unbacked) -> Problem {
    Problem::new(
        NOT_BACKED_UP,
        "The backup of what the restore replaces cannot be made, so nothing was restored",
        format!(
            "{}. Without it the restore replaces this for good: {}. Nothing was changed.",
            unbacked.why,
            unbacked.loses.join(", ")
        ),
        Remedy::new("Put right what stands in its way, then restore again"),
    )
    .or_try(
        Remedy::new("Or go on without a backup, which is an answer of its own")
            .with_detail(format!("--without-backup {}", unbacked.agreement)),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
