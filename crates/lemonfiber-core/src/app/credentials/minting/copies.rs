//! Every other service holding a copy of a minted secret, each given the new one, and the
//! egress guard asked to hold its control server to the credential it was handed.

use super::Amid;
use crate::app::Ctx;
use crate::credential::{Propagation, Reach};
use crate::plugin::Installed;
use crate::seed::run::Secured;
use crate::seed::State;

/// What the egress guard's hold on its control credential is reported as.
const GUARD_CONTROL: &str = "the egress guard's control server";

/// Every other service holding a copy of the key of the service `of`, each given the new
/// one.
///
/// Only the copies this stack has: no indexer, no subtitle finder or no quality sync is a
/// consumer that is not there rather than one left behind. The request gate holds a key of
/// its own on the curator's adapter, and no copy of this one.
pub(super) async fn copies(ctx: &Ctx, of: &str, amid: &Amid<'_>) -> Vec<Propagation> {
    let named = amid
        .fillers
        .service(of)
        .map_or(of, |filler| filler.name.as_str());
    let held = [
        (
            crate::seed::run::resync_application(ctx, amid.fillers, of).await,
            format!("supplies {named} with indexers"),
        ),
        (
            crate::seed::run::rewatch(ctx, amid.fillers, of).await,
            format!("finds subtitles for {named}"),
        ),
        (
            crate::seed::run::reprofile(ctx, amid.fillers, of).await,
            format!("holds {named}'s quality profiles"),
        ),
    ];
    let mut copies = Vec::new();
    for (holders, what) in held {
        for (holder, state) in holders {
            copies.push(copy(format!("{holder}, which {what}"), state));
        }
    }
    copies
}

/// What a copy says that ended neither holding the new key nor failing in words of its
/// own.
const UNTAKEN: &str = "it did not take the new key; lemonfiber seed says why";

/// One copy, and whether it now holds the new key.
fn copy(consumer: String, state: State) -> Propagation {
    let reach = match state {
        State::Failed { detail } => Reach::Failed {
            detail: crate::config::store::withheld_text(&detail).into(),
        },
        settled if settled.is_settled() => Reach::Updated,
        _ => Reach::Failed {
            detail: UNTAKEN.into(),
        },
    };
    Propagation { consumer, reach }
}

/// The egress guard among `installed`'s services, asked to hold its control server to
/// the credential it now holds, where it did more than hold it at once.
pub(super) async fn secured(
    ctx: &Ctx,
    installed: &Installed,
    amid: &Amid<'_>,
) -> Option<Propagation> {
    let secured = guarded(ctx, installed, amid).await?;
    told(&secured)
}

/// What asking the egress guard among `installed`'s services to hold its control server to
/// the credential it now holds came to, where it did more than hold it at once.
pub(super) async fn guarded(ctx: &Ctx, installed: &Installed, amid: &Amid<'_>) -> Option<Secured> {
    let now = ctx.seams.clock.now();
    crate::seed::run::secured_by(ctx, amid.fillers, &installed.plugin, now).await
}

/// How far the credential reached a guard that came to `secured`; nothing where it has no
/// control server to hold.
pub(super) fn told(secured: &Secured) -> Option<Propagation> {
    match secured {
        Secured::Restarted { service } => Some(Propagation::updated(&format!(
            "{service}, restarted to take it up"
        ))),
        Secured::Untaken { .. } => Some(Propagation::failed(GUARD_CONTROL, secured.said())),
        Secured::Uncontrolled { .. } => None,
    }
}

#[cfg(test)]
mod tests;
