//! Where what is mounted in a container of an image comes to lie, its links followed.
//!
//! The engine follows an image's links as it mounts, so a path asked for is not always the
//! path written to. A container of the image is created and never started, on no network, and
//! the engine is asked about each step of each path in it: it answers a link with where the
//! link ends once every link after it is followed. The container goes with its volumes.

use bollard::models::{ContainerCreateBody, HostConfig};
use bollard::query_parameters::{
    ContainerArchiveInfoOptionsBuilder, CreateContainerOptions, RemoveContainerOptionsBuilder,
};
use bollard::Docker;

use lemonfiber_ports::docker::{Failure, Led, Lying};

use super::{inspected, NOT_FOUND};
use crate::docker::Daemon;

/// What the container that is never started would run.
const NEVER_RUN: &str = "/never-run";

/// Where each of `paths`, and each volume the image `reference` names declares, comes to lie
/// in a container of it.
pub(in crate::docker) async fn lying(
    daemon: &Daemon,
    reference: &str,
    paths: &[String],
) -> Result<Lying, Failure> {
    let image = inspected(daemon, reference)
        .await?
        .ok_or_else(|| Failure::Unreachable {
            reason: format!("it holds no image {reference}"),
        })?;
    let volumes = image
        .config
        .and_then(|config| config.volumes)
        .unwrap_or_default();
    let docker = daemon.client().await?;
    let created = docker
        .create_container(None::<CreateContainerOptions>, unstarted(reference))
        .await
        .map_err(|error| daemon.refused(&error))?;
    let led = led(docker, &created.id, paths.iter().chain(&volumes)).await;
    let options = RemoveContainerOptionsBuilder::default()
        .force(true)
        .v(true)
        .build();
    let _ = docker.remove_container(&created.id, Some(options)).await;
    Ok(Lying {
        led: led.map_err(|error| daemon.refused(&error))?,
        volumes,
    })
}

/// A container of `reference` on no network, to be created and never started.
fn unstarted(reference: &str) -> ContainerCreateBody {
    ContainerCreateBody {
        image: Some(reference.to_owned()),
        entrypoint: Some(vec![NEVER_RUN.to_owned()]),
        network_disabled: Some(true),
        host_config: Some(HostConfig {
            network_mode: Some("none".to_owned()),
            ..HostConfig::default()
        }),
        ..ContainerCreateBody::default()
    }
}

/// Each of `paths` a link leads elsewhere in `container`, and where.
async fn led<'p>(
    docker: &Docker,
    container: &str,
    paths: impl Iterator<Item = &'p String>,
) -> Result<Vec<Led>, bollard::errors::Error> {
    let mut led = Vec::new();
    for path in paths {
        if let Some(to) = landing(docker, container, path).await? {
            led.push(Led {
                path: path.clone(),
                to,
            });
        }
    }
    Ok(led)
}

/// Where `path` comes to lie in `container`, or none where no step of it is a link.
async fn landing(
    docker: &Docker,
    container: &str,
    path: &str,
) -> Result<Option<String>, bollard::errors::Error> {
    let mut at = String::new();
    let mut landing: Option<String> = None;
    for step in path.split('/').filter(|step| !step.is_empty()) {
        at = format!("{at}/{step}");
        let options = ContainerArchiveInfoOptionsBuilder::default()
            .path(&at)
            .build();
        let beneath = landing.map(|to| format!("{}/{step}", to.trim_end_matches('/')));
        landing = match docker
            .get_container_archive_info(container, Some(options))
            .await
        {
            Ok(found) if found.link_target.is_empty() || found.link_target == at => beneath,
            Ok(found) => Some(found.link_target),
            Err(bollard::errors::Error::DockerResponseServerError {
                status_code: NOT_FOUND,
                ..
            }) => beneath,
            Err(error) => return Err(error),
        };
    }
    Ok(landing)
}
