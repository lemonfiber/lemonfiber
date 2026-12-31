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
use crate::app::targets::DownloadTarget;
use crate::ports::service::Filed;
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// Why nothing is known of a client nothing here can ask.
const UNREACHED: &str = "lemonfiber cannot ask it";

/// Where a download client puts a download without a category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Lands {
    /// Beneath the data location.
    Beneath,
    /// Outside it, with what is said of that.
    Outside(String),
    /// Not said: the client answers and names no folder.
    Unsaid,
    /// Not known, since the client gave no answer that reads, with why.
    Unknown(String),
}

/// What is known of one download client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Landing {
    /// The id the client runs under.
    pub(crate) service: String,
    /// The client's name.
    pub(crate) name: String,
    /// Where it puts a download without a category.
    pub(crate) lands: Lands,
}

/// What is known of every download client among `fillers`, in the order they are declared.
pub(crate) async fn landings(ctx: &Ctx, fillers: &Fillers) -> Vec<Landing> {
    let mut found = Vec::new();
    for declared in crate::app::targets::declared_downloads(ctx, fillers).await {
        let (service, name) = fillers
            .service(&declared.id)
            .map(|filler| fillers.fronted_by(filler).unwrap_or(filler))
            .map_or((&declared.id, &declared.id), |filler| {
                (&filler.id, &filler.name)
            });
        found.push(Landing {
            service: service.clone(),
            name: name.clone(),
            lands: lands(ctx, declared.target.as_ref(), service, name).await,
        });
    }
    found
}

/// Where the client `name`, running as `service` and asked through `target`, puts a download
/// without a category.
async fn lands(ctx: &Ctx, target: Option<&DownloadTarget>, service: &str, name: &str) -> Lands {
    let Some(target) = target else {
        return Lands::Unknown(UNREACHED.to_owned());
    };
    let client = target.client();
    let held = match client.filing().filed().await {
        Ok(held) => held,
        Err(failure) => return Lands::Unknown(failure.to_string()),
    };
    let Some(folder) = Filed::without_a_category(&held) else {
        return Lands::Unsaid;
    };
    if is_beneath(folder, DATA_ROOT) {
        return Lands::Beneath;
    }
    let inside = mounted(ctx, service, folder).await == Some(false);
    Lands::Outside(outside(name, folder, &filed_beneath(&held), inside))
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

/// The folder a client that answers `held` has its categories filed beneath: the one it keeps
/// everything in, where that is beneath the data location, and the one lemonfiber files
/// every category beneath otherwise.
fn filed_beneath(held: &[Filed]) -> String {
    held.iter()
        .filter_map(|one| one.one_folder.as_deref())
        .find(|kept| is_beneath(kept, DATA_ROOT))
        .map_or_else(complete, str::to_owned)
}

/// What is said of `name` putting a download without a category in `folder` rather than
/// `beneath`, with what becomes of it where the folder is known to be `inside` the container
/// alone. Every folder is named by its path inside the container.
fn outside(name: &str, folder: &str, beneath: &str, inside: bool) -> String {
    let lost = if inside {
        " Nothing is mounted there, so such a download fails, or is lost when the container is \
         made again."
    } else {
        ""
    };
    format!(
        "{name} puts a download without a category in {folder} inside its container, which is \
         not beneath {DATA_ROOT}. lemonfiber does not file such a download.{lost} To change the folder, in \
         {name}'s own settings and in this order: turn off that what is downloaded moves along \
         with the folder, change the folder to {beneath}, which is its path inside the \
         container, and turn moving along on again if you want it"
    )
}

/// What the seed says of each download client that puts a download without a category
/// outside the data location.
pub(super) async fn noted(ctx: &Ctx, fillers: &Fillers) -> Vec<Wiring> {
    landings(ctx, fillers)
        .await
        .into_iter()
        .filter_map(|landing| match landing.lands {
            Lands::Outside(note) => Some(Wiring::settled(
                format!("{} downloads without a category", landing.name),
                State::Noted { note },
            )),
            Lands::Beneath | Lands::Unsaid | Lands::Unknown(_) => None,
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests;
