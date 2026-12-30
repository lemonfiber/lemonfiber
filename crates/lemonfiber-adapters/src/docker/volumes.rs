//! The volumes the engine keeps for a service, asked after and copied out over the
//! Engine API, and a directory of this machine it is made to read anew.
//!
//! Either is reached through a container, so one is created with it mounted
//! read-only, never started, asked for an archive of the mount, and removed. The volume
//! itself is never written and never removed. The image the container is created from is
//! the service's own, fetched first where the engine does not hold it and may.

use std::path::Path;

use async_trait::async_trait;
use bollard::models::{ContainerCreateBody, HostConfig, Mount, MountType};
use bollard::query_parameters::{
    CreateImageOptionsBuilder, DownloadFromContainerOptionsBuilder, RemoveContainerOptionsBuilder,
};
use bollard::Docker;
use tokio_stream::StreamExt as _;

use lemonfiber_ports::docker::{EngineVolumes, Failure, Uncopied, VolumeCopy};

use super::Daemon;

/// Where what is read is mounted in the container that reaches it.
const FROM: &str = "/from";

/// The status the engine answers a volume or an image it has not got with.
const NOT_THERE: u16 = 404;

#[async_trait]
impl EngineVolumes for Daemon {
    async fn kept(&self, name: &str) -> Result<bool, Failure> {
        kept(self, name).await
    }

    async fn copied(&self, copy: &VolumeCopy<'_>) -> Result<(), Uncopied> {
        let archive = handed_over(self, copy).await?;
        crate::filesystem::unpacked(&archive, copy.into, copy.within).map_err(|fault| {
            Uncopied::Failed(Failure::Unreachable {
                reason: fault.message,
            })
        })
    }

    async fn read_anew(&self, directory: &Path, image: &str) -> Result<(), Failure> {
        read_anew(self, directory, image).await
    }
}

/// Everything in `directory` read by the engine and dropped.
async fn read_anew(daemon: &Daemon, directory: &Path, image: &str) -> Result<(), Failure> {
    let docker = daemon.client().await?;
    let mount = (MountType::BIND, directory.display().to_string());
    let created = create(docker, mount, image)
        .await
        .map_err(|error| daemon.refused(&error))?;
    let read = each_chunk(daemon, docker, &created.id, &mut |_| Ok(())).await;
    taken_away(docker, &created.id).await;
    read
}

/// Whether the engine keeps the volume `name`.
async fn kept(daemon: &Daemon, name: &str) -> Result<bool, Failure> {
    match daemon.client().await?.inspect_volume(name).await {
        Ok(_) => Ok(true),
        Err(bollard::errors::Error::DockerResponseServerError {
            status_code: NOT_THERE,
            ..
        }) => Ok(false),
        Err(error) => Err(daemon.refused(&error)),
    }
}

/// The archive of the volume `copy` names, read through a container that is created for it,
/// fetching its image first where the engine does not hold it and may, and removed after.
async fn handed_over(daemon: &Daemon, copy: &VolumeCopy<'_>) -> Result<Vec<u8>, Uncopied> {
    let docker = daemon.client().await?;
    let volume = || (MountType::VOLUME, copy.name.to_owned());
    let created = match create(docker, volume(), copy.image).await {
        Err(bollard::errors::Error::DockerResponseServerError {
            status_code: NOT_THERE,
            ..
        }) => {
            if !copy.pull {
                return Err(Uncopied::NoImage {
                    image: copy.image.to_owned(),
                });
            }
            pulled(docker, copy.image)
                .await
                .map_err(|error| Uncopied::Unfetched {
                    reason: super::wording(&error),
                })?;
            create(docker, volume(), copy.image).await
        }
        other => other,
    }
    .map_err(|error| daemon.refused(&error))?;
    let archive = archived(daemon, docker, &created.id).await;
    taken_away(docker, &created.id).await;
    Ok(archive?)
}

/// Remove the container `id`.
async fn taken_away(docker: &Docker, id: &str) {
    let options = RemoveContainerOptionsBuilder::default().force(true).build();
    let _ = docker.remove_container(id, Some(options)).await;
}

/// Create the container that reaches `mount`, unstarted.
async fn create(
    docker: &Docker,
    mount: (MountType, String),
    image: &str,
) -> Result<bollard::models::ContainerCreateResponse, bollard::errors::Error> {
    docker
        .create_container(
            None::<bollard::query_parameters::CreateContainerOptions>,
            reaching(mount, image),
        )
        .await
}

/// The container that reaches a volume by its name or a directory by its path: created from
/// `image`, that mounted read-only, and no network.
fn reaching((typ, source): (MountType, String), image: &str) -> ContainerCreateBody {
    ContainerCreateBody {
        image: Some(image.to_owned()),
        network_disabled: Some(true),
        host_config: Some(HostConfig {
            mounts: Some(vec![Mount {
                typ: Some(typ),
                source: Some(source),
                target: Some(FROM.to_owned()),
                read_only: Some(true),
                ..Mount::default()
            }]),
            network_mode: Some("none".to_owned()),
            ..HostConfig::default()
        }),
        ..ContainerCreateBody::default()
    }
}

/// Pull `image`, waiting for the engine to finish.
pub(super) async fn pulled(docker: &Docker, image: &str) -> Result<(), bollard::errors::Error> {
    let options = CreateImageOptionsBuilder::default()
        .from_image(image)
        .build();
    let mut progress = docker.create_image(Some(options), None, None);
    while let Some(step) = progress.next().await {
        step?;
    }
    Ok(())
}

/// The archive of what the container `id` sees at the volume's mount, refused where it
/// is larger than lemonfiber unpacks.
async fn archived(daemon: &Daemon, docker: &Docker, id: &str) -> Result<Vec<u8>, Failure> {
    let mut archive = Vec::new();
    each_chunk(daemon, docker, id, &mut |chunk| {
        archive.extend_from_slice(chunk);
        bounded(archive.len(), ARCHIVED_AT_MOST)
    })
    .await?;
    Ok(archive)
}

/// Hand `taking` the archive of what the container `id` sees at its mount, piece by piece.
async fn each_chunk(
    daemon: &Daemon,
    docker: &Docker,
    id: &str,
    taking: &mut (dyn FnMut(&[u8]) -> Result<(), Failure> + Send),
) -> Result<(), Failure> {
    let options = DownloadFromContainerOptionsBuilder::default()
        .path(FROM)
        .build();
    let mut chunks = docker.download_from_container(id, Some(options));
    while let Some(chunk) = chunks.next().await {
        taking(&chunk.map_err(|error| daemon.refused(&error))?)?;
    }
    Ok(())
}

/// The most an archive of a volume may hold before it is refused: room for the headers
/// and padding beside everything lemonfiber unpacks.
const ARCHIVED_AT_MOST: u64 = crate::filesystem::UNPACKED_AT_MOST.saturating_mul(2);

/// Refuse an archive of `held` bytes where it is more than `at_most`.
fn bounded(held: usize, at_most: u64) -> Result<(), Failure> {
    if held as u64 > at_most {
        return Err(Failure::Unreachable {
            reason: "the volume holds more than lemonfiber copies".to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
