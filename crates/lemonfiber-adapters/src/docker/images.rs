//! Correlating pulled images with the containers standing on them.
//!
//! The engine answers the two halves separately — `/images/json` says what is on
//! disk and how big it is, `/containers/json` says what is built on what — and
//! neither answers the question removal asks, which is whether taking an image away
//! would take something outside this stack with it.
//!
//! Correlation is by image id and falls back to the name a container was started
//! from. Both are needed: a container started from `linuxserver/sonarr:4.0.15`
//! reports that name and the id it resolved to, and an image re-tagged since keeps
//! the id while losing the name.
//!
//! **An image pulled by digest carries no tag.** A stack that names
//! `linuxserver/sonarr:4.0.20@sha256:…` is pulled by the digest, and the engine files
//! the image under `linuxserver/sonarr@sha256:…` and nothing else — the version lives
//! only in the name the container was started from. So an image is reported under its
//! tags, its digests, and every name a container was started from it by.
//!
//! The correlation is pure, so every case of it is driven without a daemon. What one image is
//! and how a container of it starts is asked of the engine beside it.

mod lying;

use std::collections::HashMap;

use bollard::models::{ContainerSummary, ImageSummary};

use lemonfiber_ports::docker::{Failure, Image, Start};

use super::PROJECT_LABEL;
pub(super) use lying::lying;

/// The Compose projects standing on each image, keyed by image id and by every name
/// a container was started from.
///
/// Both keys point at the same list, so a lookup by either finds it. A container
/// under no Compose project contributes an empty entry rather than none at all,
/// because an image something outside Compose is built on is exactly as unsafe to
/// remove as one another project holds.
fn standing(containers: &[ContainerSummary]) -> HashMap<String, Vec<String>> {
    let mut held: HashMap<String, Vec<String>> = HashMap::new();
    for container in containers {
        let project = container
            .labels
            .as_ref()
            .and_then(|labels| labels.get(PROJECT_LABEL))
            .cloned()
            .unwrap_or_default();
        for key in [container.image_id.as_ref(), container.image.as_ref()]
            .into_iter()
            .flatten()
        {
            held.entry(key.clone()).or_default().push(project.clone());
        }
    }
    held
}

/// Every image, with the projects standing on it.
///
/// A negative size is the engine saying it has not calculated one, which becomes
/// zero rather than a wrapped figure: an unknown size understates a total, and a
/// total nobody could believe is worse than one that is short.
pub(super) fn correlate(images: Vec<ImageSummary>, containers: &[ContainerSummary]) -> Vec<Image> {
    let held = standing(containers);
    images
        .into_iter()
        .map(|image| {
            let mut projects: Vec<String> = std::iter::once(&image.id)
                .chain(image.repo_tags.iter())
                .chain(image.repo_digests.iter())
                .filter_map(|key| held.get(key))
                .flatten()
                .cloned()
                .collect();
            projects.sort_unstable();
            projects.dedup();
            let mut names: Vec<String> = image
                .repo_tags
                .into_iter()
                .chain(image.repo_digests)
                .chain(started_as(containers, &image.id))
                .collect();
            names.sort_unstable();
            names.dedup();
            Image {
                tags: names,
                bytes: u64::try_from(image.size).unwrap_or_default(),
                projects,
            }
        })
        .collect()
}

/// Every name a container was started from this image by.
fn started_as<'a>(
    containers: &'a [ContainerSummary],
    id: &'a str,
) -> impl Iterator<Item = String> + 'a {
    containers
        .iter()
        .filter(move |container| container.image_id.as_deref() == Some(id))
        .filter_map(|container| container.image.clone())
}

/// The engine's id for the image `reference` names on `daemon`'s machine, or none where it
/// names none there.
pub(super) async fn identified(
    daemon: &super::Daemon,
    reference: &str,
) -> Result<Option<String>, Failure> {
    Ok(inspected(daemon, reference)
        .await?
        .and_then(|inspected| inspected.id))
}

/// How a container of the image `reference` names starts, pulling the image first where the
/// engine holds none and `pull`; none where it holds none still.
pub(super) async fn started(
    daemon: &super::Daemon,
    reference: &str,
    pull: bool,
) -> Result<Option<Start>, Failure> {
    let mut held = inspected(daemon, reference).await?;
    if held.is_none() && pull {
        super::volumes::pulled(daemon.client().await?, reference)
            .await
            .map_err(|error| daemon.refused(&error))?;
        held = inspected(daemon, reference).await?;
    }
    Ok(held.map(|held| {
        let config = held.config.unwrap_or_default();
        Start {
            entrypoint: config.entrypoint.unwrap_or_default(),
            command: config.cmd.unwrap_or_default(),
        }
    }))
}

/// What the engine says of the image `reference` names, or none where it holds none.
async fn inspected(
    daemon: &super::Daemon,
    reference: &str,
) -> Result<Option<bollard::models::ImageInspect>, Failure> {
    let docker = daemon.client().await?;
    match docker
        .inspect_image(
            reference,
            None::<bollard::query_parameters::InspectImageOptions>,
        )
        .await
    {
        Ok(inspected) => Ok(Some(inspected)),
        Err(bollard::errors::Error::DockerResponseServerError {
            status_code: NOT_FOUND,
            ..
        }) => Ok(None),
        Err(error) => Err(daemon.refused(&error)),
    }
}

/// What the engine answers about an image it does not hold.
const NOT_FOUND: u16 = 404;

#[cfg(test)]
mod tests;
