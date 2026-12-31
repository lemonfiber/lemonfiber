//! Where each download client puts a download somebody adds without a category.
//!
//! lemonfiber files a download by its category, so one without is filed nowhere. A client
//! says which folder it puts such a download in, and one outside the data location is said
//! with how to change it. The folder itself is left as it is: a client may move everything it
//! holds along with it.

use std::path::Path;

use super::baseline::DATA_ROOT;
use super::filing::{complete, is_beneath};
use super::Ctx;
use crate::ports::service::Filed;
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// Where one download client puts a download without a category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Landing {
    /// The id the client runs under.
    pub(crate) service: String,
    /// The client's name.
    pub(crate) name: String,
    /// What is said of a folder outside the data location; nothing where it is beneath it.
    pub(crate) note: Option<String>,
}

/// Where each download client among `fillers` that says so puts a download without a
/// category. One that does not answer, or does not say, is left out.
pub(crate) async fn landings(ctx: &Ctx, fillers: &Fillers) -> Vec<Landing> {
    let mut found = Vec::new();
    for target in crate::app::targets::download_targets(ctx, fillers).await {
        let client = target.client();
        let held = client.filing().filed().await.unwrap_or_default();
        let Some(folder) = Filed::without_a_category(&held) else {
            continue;
        };
        let (service, name) = fillers
            .service(&target.service)
            .map(|filler| fillers.fronted_by(filler).unwrap_or(filler))
            .map_or((&target.service, &target.service), |filler| {
                (&filler.id, &filler.name)
            });
        let note = if is_beneath(folder, DATA_ROOT) {
            None
        } else {
            Some(outside(
                name,
                folder,
                mounted(ctx, service, folder).await == Some(false),
            ))
        };
        found.push(Landing {
            service: service.clone(),
            name: name.clone(),
            note,
        });
    }
    found
}

/// Whether anything is mounted at `folder` in the container of `service`, or above it;
/// nothing where that cannot be read.
async fn mounted(ctx: &Ctx, service: &str, folder: &str) -> Option<bool> {
    let containers = ctx.seams.engine.list(&ctx.settings.project).await.ok()?;
    let container = containers
        .into_iter()
        .find(|one| one.service == service && !one.one_off)?;
    let mounts = ctx.seams.locations.mounted(&container.id).await.ok()??;
    Some(
        mounts
            .iter()
            .any(|mount| Path::new(folder).starts_with(&mount.destination)),
    )
}

/// What is said of `name` putting a download without a category in `folder`, with what
/// becomes of it where the folder is known to be `inside` the container alone.
fn outside(name: &str, folder: &str, inside: bool) -> String {
    let lost = if inside {
        " Nothing is mounted there, so such a download fails, or is lost when the container is \
         made again."
    } else {
        ""
    };
    format!(
        "{name} puts a download without a category in {folder}, which is not beneath \
         {DATA_ROOT}. lemonfiber does not file such a download.{lost} To change the folder, in \
         {name}'s own settings and in this order: turn off that what is downloaded moves along \
         with the folder, change the folder to {}, and turn moving along on again if you want \
         it",
        complete()
    )
}

/// What the seed says of each download client that puts a download without a category
/// outside the data location.
pub(super) async fn noted(ctx: &Ctx, fillers: &Fillers) -> Vec<Wiring> {
    landings(ctx, fillers)
        .await
        .into_iter()
        .filter_map(|landing| {
            landing.note.map(|note| {
                Wiring::settled(
                    format!("{} downloads without a category", landing.name),
                    State::Noted { note },
                )
            })
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests;
