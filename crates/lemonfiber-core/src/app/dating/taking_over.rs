//! What taking a setup over comes to for a service that says which data it takes.
//!
//! A setup somebody else built says the version of its data as it runs, or by the image it
//! stands on. Data older than the service takes, or of a version neither of them says, is
//! not taken over: lemonfiber converts nothing, and leaves that setup running as it is.

use lemonfiber_manifest::version::{against, Standing};

use super::finding::{answered, is_one};
use super::refusing::LOST;
use crate::app::Ctx;
use crate::migration::image::{repository, standing_on};
use crate::model::{CarryingReport, MigrationReport};
use crate::plugin::{Installed, Placed};
use crate::ports::docker::{Container, Image};

/// What an image that names no version is reported as.
const UNSAID: &str = "unknown";

/// Every plugin this build pins that says of a service which data it takes.
pub(crate) fn asking() -> Vec<Installed> {
    let mut pinned = crate::app::plugins::every_one_this_build_pins();
    pinned.retain(|one| {
        one.services
            .iter()
            .any(|placed| placed.fields.data.is_some())
    });
    pinned
}

/// Put in `survey` what taking over comes to for each service of `asking`, in place of what
/// the image it stands on alone would say, where its data is not taken.
pub(crate) async fn held(
    ctx: &Ctx,
    (seen, images): (&[Container], &[Image]),
    asking: &[Installed],
    survey: &mut MigrationReport,
) {
    let projects: Vec<String> = survey
        .standing
        .iter()
        .map(|standing| standing.project.clone())
        .collect();
    for placed in asking.iter().flat_map(|one| &one.services) {
        for project in &projects {
            if let Some(refused) = refused(ctx, (seen, images), placed, project).await {
                survey
                    .carrying
                    .retain(|one| one.service != refused.service || one.refused);
                survey.carrying.push(refused);
            }
        }
    }
    survey
        .carrying
        .sort_by(|one, two| one.service.cmp(&two.service));
}

/// Why `placed` does not take over what `project` holds of it; nothing where `project` holds
/// none, or data it takes.
async fn refused(
    ctx: &Ctx,
    (seen, images): (&[Container], &[Image]),
    placed: &Placed,
    project: &str,
) -> Option<CarryingReport> {
    let data = placed.fields.data.as_ref()?;
    let theirs: Vec<Container> = seen
        .iter()
        .filter(|one| one.project == project && one.service == placed.service)
        .cloned()
        .collect();
    if theirs.is_empty() && !stands(images, project, &placed.image) {
        return None;
    }
    let tagged = standing_on(images, project, &placed.image);
    let version = answered(ctx, &theirs, placed, data.asked.as_ref())
        .await
        .or_else(|| tagged.clone().filter(|tag| is_one(tag)));
    let at = directory(&theirs, placed);
    let afresh = format!(
        "Starting afresh with lemonfiber's own instead: {LOST} The household's own files are not \
         touched, and lemonfiber deletes none of the old data"
    );
    let (verdict, because) = match &version {
        Some(version) if against(version, &data.from) == Standing::Earlier => (
            "too old",
            format!(
                "its data{at} is of version {version}, and lemonfiber's takes data from {} on; \
                 leave it running, or update it to {} first. {afresh}",
                data.from, data.from
            ),
        ),
        Some(_) => return None,
        None => (
            "cannot tell",
            format!(
                "which version wrote its data{at} cannot be told, and lemonfiber's takes data \
                 from {} on; start it as it is now, so that it can say its version, and look \
                 again. {afresh}",
                data.from
            ),
        ),
    };
    Some(CarryingReport {
        service: placed.service.clone(),
        existing: version.or(tagged).unwrap_or_else(|| UNSAID.to_owned()),
        ours: placed.tag.clone(),
        verdict: verdict.to_owned(),
        because,
        backup_first: false,
        refused: true,
    })
}

/// Where one of `theirs` keeps what `placed` keeps in its configuration directory, as the words
/// after its data; nothing where none mounts a directory there.
fn directory(theirs: &[Container], placed: &Placed) -> String {
    let inside = std::path::Path::new(crate::project::entry::configuration(&placed.config_path));
    theirs
        .iter()
        .flat_map(|one| &one.mounts)
        .find(|mount| mount.destination == inside)
        .map(|mount| format!(" in {}", mount.source.display()))
        .unwrap_or_default()
}

/// Whether `project` stands on `image`, whichever version of it.
fn stands(images: &[Image], project: &str, image: &str) -> bool {
    images
        .iter()
        .filter(|pulled| pulled.projects.iter().any(|held| held == project))
        .any(|pulled| pulled.tags.iter().any(|tag| repository(tag) == image))
}

#[cfg(test)]
mod tests;
