//! Whether the operator's own server sees the stack's media folders, and the path it knows
//! them under.
//!
//! It is asked, as lemonfiber's own account there, about a file that is in a folder already,
//! and which libraries read that folder. Nothing is made or removed at that server or in the
//! folder for it.

use super::{read, standing_now, Candidate};
use crate::app::targets::connected::{recorded, Connected};
use crate::app::{targets, Ctx};
use crate::connecting::folders::{held, is_whole, within, Held};
use crate::connecting::refusing;
use crate::connecting::stating::cut;
use crate::error::Problem;
use crate::model::{ConnectionFolder, ConnectionReport, FolderSight};
use crate::ports::service::{Connecting as _, FolderSeen, RootFolder};
use crate::reconfigure::relocating::MOUNT;
use crate::settings::own::MEDIA_FOLDER_THERE;

/// The most characters of a library's name that are shown.
const LONGEST_LIBRARY: usize = 64;

/// What is asked of the server about the stack's media folders, in words.
pub(super) const READS: [&str; 2] = [
    "whether that server sees one file that is already in each of lemonfiber's media folders",
    "the names and folders of every library on that server, of which lemonfiber keeps only \
     those that read its media folder",
];

/// How the connected server stands, with each media folder of the stack.
pub(super) async fn reading(ctx: &Ctx) -> Result<ConnectionReport, Box<Problem>> {
    let report = read(ctx)?;
    let connected = recorded(ctx)?.filter(|connected| !connected.returning);
    Ok(match connected {
        Some(connected) => ConnectionReport {
            folders: folders(ctx, &connected).await,
            ..report
        },
        None => report,
    })
}

/// Record that the server knows the stack's media folder under `given`, and ask it there.
pub(super) async fn known_as(ctx: &Ctx, given: &str) -> Result<ConnectionReport, Box<Problem>> {
    let connected = standing_now(ctx)?;
    let given = given.trim();
    if !is_whole(given) {
        return Err(Box::new(refusing::not_a_folder(given)));
    }
    if !ctx.dry_run {
        crate::settings::noted(ctx, MEDIA_FOLDER_THERE, Some(given))?;
    }
    Ok(ConnectionReport {
        folders: asked(ctx, &connected, Some(given)).await,
        ..read(ctx)?
    })
}

/// Each media folder of the stack, and whether the server `connected` names sees it.
pub(crate) async fn folders(ctx: &Ctx, connected: &Connected) -> Vec<ConnectionFolder> {
    let known = crate::settings::media_folder_there(ctx);
    asked(ctx, connected, known.as_deref()).await
}

/// Each media folder of the stack, asked about beneath `known`, or at its path here where the
/// server is known to call it nothing else. Once the server does not answer it is asked no
/// more.
async fn asked(ctx: &Ctx, connected: &Connected, known: Option<&str>) -> Vec<ConnectionFolder> {
    let (Some(data_root), Ok(manifest)) = (
        targets::data_root(ctx),
        ctx.stack.checked_manifest(ctx.today()),
    ) else {
        return Vec::new();
    };
    let mut server = match Candidate::here(ctx) {
        Ok(candidate) if connected.account.is_some() => candidate.asked(ctx).await.ok(),
        _ => None,
    };
    let mut folders = Vec::new();
    for (media_type, path) in
        crate::seed::run::media_folders(&targets::fillers_here(ctx, &manifest))
    {
        let there = known.map(|known| within(known, &media_type));
        let folder = RootFolder { path, media_type };
        let Some(host) = crate::seed::on_host(&folder, MOUNT, &data_root) else {
            continue;
        };
        let path = host.display().to_string();
        let there = there.unwrap_or_else(|| path.clone());
        let holds = tokio::task::spawn_blocking(move || held(&host))
            .await
            .unwrap_or(Held::Unread);
        let answer = match (&server, &holds) {
            (Some(server), Held::File(entry)) => server.sees(&there, entry).await.ok(),
            _ => None,
        };
        if answer.is_none() && matches!(holds, Held::File(_)) {
            server = None;
        }
        folders.push(ConnectionFolder {
            path,
            there,
            seen: sight(&holds, answer.as_ref()),
            compared_exactly: answer.as_ref().is_some_and(|answer| answer.exactly),
            libraries: answer.map_or_else(Vec::new, |answer| {
                answer
                    .read_by
                    .iter()
                    .map(|name| cut(name, LONGEST_LIBRARY))
                    .collect()
            }),
        });
    }
    folders
}

/// What a folder that `holds` this comes to, given the server's `answer` about it.
const fn sight(holds: &Held, answer: Option<&FolderSeen>) -> FolderSight {
    match (holds, answer) {
        (_, Some(FolderSeen { seen: true, .. })) => FolderSight::Seen,
        (_, Some(FolderSeen { seen: false, .. })) => FolderSight::NotSeen,
        (Held::Nothing, None) => FolderSight::Empty,
        (Held::File(_) | Held::Unread, None) => FolderSight::NotAsked,
    }
}

#[cfg(test)]
mod tests;
