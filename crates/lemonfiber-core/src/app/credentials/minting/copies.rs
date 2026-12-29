//! The copies of a minted key other services hold, each given the new one in the run that
//! replaces it.

use super::Amid;
use crate::app::Ctx;
use crate::credential::{Propagation, Reach};
use crate::seed::State;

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
pub(super) const UNTAKEN: &str = "it did not take the new key; lemonfiber seed says why";

/// One copy, and whether it now holds the new key.
pub(super) fn copy(consumer: String, state: State) -> Propagation {
    let reach = match state {
        State::Failed { detail } => Reach::Failed {
            detail: crate::config::store::withheld_text(&detail),
        },
        settled if settled.is_settled() => Reach::Updated,
        _ => Reach::Failed {
            detail: UNTAKEN.to_owned(),
        },
    };
    Propagation { consumer, reach }
}
