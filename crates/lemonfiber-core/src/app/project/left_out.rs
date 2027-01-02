//! What a start refused or left out since the files of a service could not be carried over,
//! written down, so that status and the doctor say it for as long as it holds: nobody reads
//! the answer of a start at boot.

use std::collections::BTreeMap;

use lemonfiber_ports::docker::Container;
use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::config::paths::LEFT_OUT as FILE;
use crate::error::{Diagnose as _, Problem};
use crate::model::{LeftOut, Waiting};

/// One service left out, as it is written down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Noted {
    /// The service, and what it waits for.
    left: LeftOut,
    /// The container it kept, by the engine's id.
    container: Option<String>,
    /// Whether that container was of the entry the project gives the service: it was to go for
    /// another reason, such as a network that is gone.
    is_current: bool,
}

impl Noted {
    /// `left`, among `containers`, where the project gives each service what `digests` says.
    fn of(left: &LeftOut, containers: &[Container], digests: &BTreeMap<String, String>) -> Self {
        let container = held_by(containers, &left.service);
        Self {
            left: left.clone(),
            container: container.map(|one| one.id.clone()),
            is_current: container
                .is_some_and(|one| one.entry.as_ref() == digests.get(&left.service)),
        }
    }

    /// Whether it still holds, where the project gives the service `digest`: one that kept no
    /// container has none now, and one that kept its container has that one now, running or
    /// not, without what changed for it.
    fn holds(&self, containers: &[Container], digest: &str) -> bool {
        match (held_by(containers, &self.left.service), &self.container) {
            (None, None) => true,
            (Some(one), Some(kept)) if self.is_current => one.id == *kept,
            (Some(one), Some(_)) => one.entry.as_deref() != Some(digest),
            (None, Some(_)) | (Some(_), None) => false,
        }
    }
}

/// The container of `service` among `containers`.
fn held_by<'a>(containers: &'a [Container], service: &str) -> Option<&'a Container> {
    let mut own = containers.iter().filter(|one| !one.one_off);
    own.find(|one| one.service == service)
}

/// Write down that a start of `reached` left `now` out, in place of what an earlier one left
/// out of those.
///
/// # Errors
///
/// Where the record cannot be read or written, or the engine does not say which containers it
/// holds.
pub(super) async fn noted(
    ctx: &Ctx,
    reached: &[String],
    now: &[LeftOut],
) -> Result<(), Box<Problem>> {
    let at = crate::app::targets::beside_env(ctx, FILE);
    let before: Vec<Noted> = crate::app::record::read(at.as_deref())?;
    if before.is_empty() && now.is_empty() {
        return Ok(());
    }
    let is_judged = |one: &Noted| {
        let service = &one.left.service;
        reached.contains(service) || now.iter().any(|it| it.service == *service)
    };
    let mut held: Vec<Noted> = before
        .iter()
        .filter(|one| !is_judged(one))
        .cloned()
        .collect();
    if !now.is_empty() {
        let listed = ctx.seams.engine.list(&ctx.settings.project).await;
        let containers = listed.map_err(|failure| Box::new(failure.problem()))?;
        let digests = super::converging::digests(ctx);
        held.extend(now.iter().map(|one| Noted::of(one, &containers, &digests)));
    }
    if held == before {
        return Ok(());
    }
    crate::app::record::keep(at.as_deref(), &held)
}

/// Each service on record for which it still holds, as [`Noted::holds`] judges it. None the
/// project declares no more, and none of `waiting`, which no start can help before the
/// operator has.
///
/// # Errors
///
/// Where the record cannot be read, or the engine does not say which containers it holds.
pub(crate) async fn standing(ctx: &Ctx, waiting: &[Waiting]) -> Result<Vec<LeftOut>, Box<Problem>> {
    let at = crate::app::targets::beside_env(ctx, FILE);
    let held: Vec<Noted> = crate::app::record::read(at.as_deref())?;
    if held.is_empty() {
        return Ok(Vec::new());
    }
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let containers = listed.map_err(|failure| Box::new(failure.problem()))?;
    let digests = super::converging::digests(ctx);
    let waits = |service: &str| waiting.iter().any(|one| one.service == service);
    Ok(held
        .into_iter()
        .filter(|one| !waits(&one.left.service))
        .filter(|one| {
            let digest = digests.get(&one.left.service);
            digest.is_some_and(|digest| one.holds(&containers, digest))
        })
        .map(|one| one.left)
        .collect())
}

#[cfg(test)]
mod tests;
