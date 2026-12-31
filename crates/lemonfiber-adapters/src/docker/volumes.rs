//! The volumes the engine keeps for a service, asked after and read over the Engine API.
//!
//! A volume is reached as a service's directories are: through a container made of nothing but
//! what is read, never started and removed after. The volume itself is never written and never
//! removed.

use std::collections::HashMap;
use std::path::PathBuf;

use async_trait::async_trait;
use bollard::models::{ContainerInspectResponse, ImageInspect, Mount, MountType};
use bollard::query_parameters::{
    InspectContainerOptions, InspectImageOptions, ListVolumesOptionsBuilder,
};

use lemonfiber_ports::docker::{EngineVolumes, Failure, Nameless, Owner, Taking, Unmoved, TREES};

use super::{trees, Daemon};

/// The status the engine answers a volume or a container it has not got with.
const NOT_THERE: u16 = 404;

/// What the engine calls a mount that is one of its own volumes.
const VOLUME: &str = "volume";

/// What is put after a service's id in the name of the container that reads a volume of its,
/// which no id holds: another may be writing the service's directories at the same time.
const READING: &str = ".volume";

#[async_trait]
impl EngineVolumes for Daemon {
    async fn kept(&self, name: &str) -> Result<bool, Failure> {
        kept(self, name).await
    }

    async fn nameless(&self, id: &str) -> Result<Vec<Nameless>, Failure> {
        nameless(self, id).await
    }

    async fn declared(&self, reference: &str) -> Result<Vec<PathBuf>, Failure> {
        declared(self, reference).await
    }

    async fn adrift(&self) -> Result<Vec<String>, Failure> {
        adrift(self).await
    }

    async fn read(&self, owner: &Owner, name: &str, taking: Taking) -> Result<(), Unmoved> {
        read(self, owner, name, taking).await
    }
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

/// Each volume nobody named that the container `id` has.
async fn nameless(daemon: &Daemon, id: &str) -> Result<Vec<Nameless>, Failure> {
    let asked = daemon
        .client()
        .await?
        .inspect_container(id, None::<InspectContainerOptions>)
        .await;
    match asked {
        Ok(described) => Ok(had(described)),
        Err(bollard::errors::Error::DockerResponseServerError {
            status_code: NOT_THERE,
            ..
        }) => Ok(Vec::new()),
        Err(error) => Err(daemon.refused(&error)),
    }
}

/// Each volume nobody named among the mounts of the container `described`.
fn had(described: ContainerInspectResponse) -> Vec<Nameless> {
    described
        .mounts
        .unwrap_or_default()
        .into_iter()
        .filter(|mount| mount.typ.as_deref() == Some(VOLUME))
        .filter_map(|mount| {
            Some(Nameless {
                volume: mount.name.filter(|name| Nameless::is_given(name))?,
                at: mount.destination.filter(|at| !at.is_empty())?.into(),
            })
        })
        .collect()
}

/// Each path the image `reference` declares a volume at.
async fn declared(daemon: &Daemon, reference: &str) -> Result<Vec<PathBuf>, Failure> {
    let asked = daemon
        .client()
        .await?
        .inspect_image(reference, None::<InspectImageOptions>)
        .await;
    match asked {
        Ok(described) => Ok(volumes_of(described)),
        Err(bollard::errors::Error::DockerResponseServerError {
            status_code: NOT_THERE,
            ..
        }) => Ok(Vec::new()),
        Err(error) => Err(daemon.refused(&error)),
    }
}

/// Each path the image `described` declares a volume at.
fn volumes_of(described: ImageInspect) -> Vec<PathBuf> {
    let declared = described.config.and_then(|config| config.volumes);
    declared
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

/// Each volume nobody named that no container has.
async fn adrift(daemon: &Daemon) -> Result<Vec<String>, Failure> {
    let filters = HashMap::from([("dangling", vec!["true"])]);
    let options = ListVolumesOptionsBuilder::default()
        .filters(&filters)
        .build();
    let listed = daemon
        .client()
        .await?
        .list_volumes(Some(options))
        .await
        .map_err(|error| daemon.refused(&error))?;
    Ok(listed
        .volumes
        .unwrap_or_default()
        .into_iter()
        .map(|volume| volume.name)
        .filter(|name| Nameless::is_given(name))
        .collect())
}

/// Hand `taking` the archive of the volume `name`. The engine makes a volume it has not got
/// for a container that names it, so it is asked for it first.
async fn read(daemon: &Daemon, owner: &Owner, name: &str, taking: Taking) -> Result<(), Unmoved> {
    if !kept(daemon, name).await? {
        return Err(Unmoved::Here {
            reason: format!("the container engine keeps no volume {name}"),
        });
    }
    let reader = Owner {
        project: owner.project.clone(),
        service: format!("{}{READING}", owner.service),
    };
    let mount = Mount {
        typ: Some(MountType::VOLUME),
        source: Some(name.to_owned()),
        target: Some(format!("/{TREES}/0")),
        read_only: Some(true),
        ..Mount::default()
    };
    trees::read_through(daemon, &reader, vec![mount], taking).await
}

#[cfg(test)]
mod tests;
