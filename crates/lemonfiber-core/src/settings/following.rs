//! What follows a setting once it is written: what is made from it brought in step, and what
//! reads it restarted.

use std::collections::BTreeMap;

use super::{own, restarting};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::SettingChange;
use crate::seed::run::Followed;

/// Whether an act that moves each setting `moves` answers for moves what the outside watcher's
/// monitors are made from: the domain or the household's host.
pub(super) fn moves_monitors(moves: impl Fn(&str) -> bool) -> bool {
    moves(own::DOMAIN) || moves(crate::config::HOUSEHOLD_HOST_SETTING)
}

/// Bring what is made from a setting `changing` moves in step with it: the dashboard's panels
/// with the search, the indexers a cross-seed tool is handed with those left out, the proxy's
/// routes with the domain, and the outside watcher's monitors with the domain and the
/// household's host.
pub(super) async fn followed(ctx: &Ctx, changing: &BTreeMap<&str, Option<&str>>) -> Followed {
    let mut followed = Followed::default();
    if changing.contains_key(own::DASHBOARD_SEARCH) {
        followed
            .unsettled
            .extend(crate::seed::run::reshown(ctx).await);
    }
    if changing.contains_key(own::CROSS_SEED_EXCLUDED) {
        followed.unsettled.extend(
            Box::pin(crate::seed::run::rehanded(ctx))
                .await
                .into_iter()
                .flatten(),
        );
    }
    if changing.contains_key(own::DOMAIN) {
        followed
            .unsettled
            .extend(crate::seed::run::rerouted(ctx).await);
    }
    if moves_monitors(|name| changing.contains_key(name)) {
        let (unsettled, watched) = crate::seed::run::rewatched(ctx).await;
        followed.unsettled.extend(unsettled);
        followed.watched = watched;
    }
    followed
}

/// Restart and start what reads the settings `changing` moves, and seed again where one of
/// them is read by a seed alone, telling `change` what came of it and `watched` what the
/// outside watcher lost to that seed.
///
/// # Errors
///
/// Where a service first started is refused.
pub(super) async fn started(
    ctx: &Ctx,
    change: &mut SettingChange,
    changing: &BTreeMap<&str, Option<&str>>,
    watched: &mut Option<String>,
) -> Result<(), Box<Problem>> {
    let seeded = if changing.contains_key(crate::plex_link::SETTING) {
        Box::pin(crate::seed::run::seeded(ctx, false)).await.ok()
    } else {
        None
    };
    change.applied = true;
    let addressed = [change.restarts.clone(), change.starts.clone()].concat();
    let (unrestarted, mut first) = restarting::first_started(ctx, &addressed).await;
    change.unrestarted = restarting::both(change.unrestarted.take(), unrestarted);
    if let Some(seeded) = seeded {
        let lost = crate::seed::run::surplus_said(&seeded.wirings);
        *watched = crate::seed::run::joined(watched.take(), lost);
        first.unclaimed.extend(seeded.stopped);
        first.unstopped.extend(seeded.unstopped);
    }
    crate::app::engine::first::refused(&first)?;
    (
        change.claimed,
        change.proved,
        change.stopped,
        change.unstopped,
    ) = (first.claimed, first.proved, first.stopped, first.unstopped);
    change.unasked = first.unasked;
    change.unchecked = first.unchecked;
    Ok(())
}
