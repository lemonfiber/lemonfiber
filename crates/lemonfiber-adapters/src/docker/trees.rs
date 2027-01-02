//! A service's directories, read and written over the Engine API.
//!
//! The engine reaches them through a container that is created with nothing but those
//! directories mounted, never started, and removed after. It is made from an image that
//! holds nothing, which the engine makes from an empty archive, so no registry is asked.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use bollard::Docker;
use bollard::body_try_stream;
use bollard::models::{ContainerCreateBody, ContainerSummary, HostConfig, Mount, MountType};
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, CreateImageOptionsBuilder, DownloadFromContainerOptionsBuilder,
    ListContainersOptionsBuilder, RemoveContainerOptionsBuilder, RemoveImageOptions,
    UploadToContainerOptionsBuilder,
};
use hyper::body::Bytes;
use tokio::sync::mpsc::{Receiver, Sender, channel};
use tokio_stream::StreamExt as _;
use tokio_stream::wrappers::ReceiverStream;

use lemonfiber_ports::contained::{MOUNT_TABLE, container};
use lemonfiber_ports::docker::{
    Failure, Giving, Lifecycle, Owner, TREES, Taking, Trees, Unmoved, Writing,
};

use super::translate::lifecycle;
use super::{Daemon, PROJECT_LABEL, SERVICE_LABEL};

/// The label every container made here carries, its value the project it was made for.
const LABEL: &str = "app.lemonfiber.files";

/// The image that holds nothing, by the name it is kept under on this machine.
const NOTHING: &str = "lemonfiber/nothing";

/// What a container is told to run, which it never does.
const NEVER: &str = "never";

/// The status the engine answers a container or an image it has not got with.
const NOT_THERE: u16 = 404;

/// How long after it was made a container is one that a run which was cut off left.
const COPIED_WITHIN: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// How many pieces of an archive wait between the engine and this machine.
const WAITING: usize = 16;

/// How large a piece of an archive is handed to the engine.
const PIECE: usize = 64 * 1024;

/// How long an archive may stand still, in either direction, before the engine is given up
/// on. How long one takes in all is not bounded, since it grows with what a service keeps.
pub(super) const STILL_FOR: Duration = Duration::from_secs(10 * 60);

/// The bound the client puts on a request in all, set where none is meant.
const UNBOUNDED: Duration = Duration::from_secs(365 * 24 * 60 * 60);

/// How many zeroes end an archive, which is all an archive of nothing holds.
const ENDING: usize = 1024;

#[async_trait]
impl Trees for Daemon {
    async fn read(&self, owner: &Owner, trees: &[PathBuf], taking: Taking) -> Result<(), Unmoved> {
        read(self, owner, trees, taking).await
    }

    async fn write(&self, owner: &Owner, trees: &[PathBuf], giving: Giving) -> Result<(), Unmoved> {
        write(self, owner, trees, giving).await
    }

    async fn writing(&self) -> Result<Vec<Writing>, Failure> {
        running(self).await
    }
}

/// Every container on this engine that is not stopped, but the one this process runs in.
async fn running(daemon: &Daemon) -> Result<Vec<Writing>, Failure> {
    let listed = daemon.every_container(daemon.client().await?).await?;
    let itself = std::fs::read_to_string(MOUNT_TABLE).unwrap_or_default();
    let itself = container(&itself);
    let others = listed.into_iter();
    let others = others.filter(|one| itself.is_none() || one.id != itself);
    Ok(others.filter_map(writing).collect())
}

/// What `summary` writes of this machine, or nothing where it is stopped. A mount the engine
/// does not call read-only is one it may write.
fn writing(summary: ContainerSummary) -> Option<Writing> {
    let is_still = matches!(
        lifecycle(summary.state),
        Lifecycle::Created | Lifecycle::Exited | Lifecycle::Dead
    );
    let labels = summary.labels.unwrap_or_default();
    let label = |name: &str| labels.get(name).cloned().unwrap_or_default();
    let names = summary.names.unwrap_or_default();
    let name = names.first().map(|name| name.trim_start_matches('/'));
    let mounts = summary.mounts.unwrap_or_default().into_iter();
    (!is_still).then(|| Writing {
        name: name.unwrap_or_default().to_owned(),
        project: label(PROJECT_LABEL),
        service: label(SERVICE_LABEL),
        sources: mounts
            .filter(|mount| mount.rw != Some(false))
            .filter_map(|mount| mount.source.map(PathBuf::from))
            .collect(),
    })
}

/// Hand `taking` the archive of `trees`, through a container removed after.
async fn read(
    daemon: &Daemon,
    owner: &Owner,
    trees: &[PathBuf],
    taking: Taking,
) -> Result<(), Unmoved> {
    read_through(daemon, owner, bound(trees, true), taking).await
}

/// Hand `taking` the archive of what `mounts` bring, each of them read-only, through a
/// container removed after.
pub(super) async fn read_through(
    daemon: &Daemon,
    owner: &Owner,
    mounts: Vec<Mount>,
    taking: Taking,
) -> Result<(), Unmoved> {
    let docker = daemon.client().await?;
    let id = held(daemon, docker, owner, &reaching(owner, mounts, true)).await?;
    let taken = taken(daemon, docker, &id, taking).await;
    let_go(docker, &id).await;
    taken
}

/// Unpack what `giving` writes over `trees`, through a container removed after.
async fn write(
    daemon: &Daemon,
    owner: &Owner,
    trees: &[PathBuf],
    giving: Giving,
) -> Result<(), Unmoved> {
    let docker = daemon.client().await?;
    let id = held(
        daemon,
        docker,
        owner,
        &reaching(owner, bound(trees, false), false),
    )
    .await?;
    let given = given(daemon, docker, &id, giving).await;
    let_go(docker, &id).await;
    given
}

/// The name of a container reaching `owner`'s directories, which no other has: two readings of
/// one service at once each have their own.
fn named(owner: &Owner) -> String {
    static MADE: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-files-{}-{}-{}",
        owner.project,
        owner.service,
        std::process::id(),
        MADE.fetch_add(1, Ordering::Relaxed)
    )
}

/// Remove every container made here for `project` that is older than any copy, which a run that
/// was cut off left.
async fn swept(docker: &Docker, project: &str) {
    let filters = HashMap::from([("label", vec![format!("{LABEL}={project}")])]);
    let options = ListContainersOptionsBuilder::default()
        .all(true)
        .filters(&filters)
        .build();
    let listed = docker.list_containers(Some(options)).await;
    for id in left_behind(&listed.unwrap_or_default(), SystemTime::now()) {
        let_go(docker, &id).await;
    }
}

/// Each of `listed` that was made longer ago than any copy takes, as of `now`.
fn left_behind(listed: &[ContainerSummary], now: SystemTime) -> Vec<String> {
    let since = now.duration_since(SystemTime::UNIX_EPOCH);
    let before = since.unwrap_or_default().saturating_sub(COPIED_WITHIN);
    let before = i64::try_from(before.as_secs()).unwrap_or(i64::MAX);
    let old = listed
        .iter()
        .filter(|one| one.created.is_some_and(|made| made < before));
    old.filter_map(|one| one.id.clone()).collect()
}

/// The mounts that bring each of `trees`, read-only where `reading`.
fn bound(trees: &[PathBuf], reading: bool) -> Vec<Mount> {
    trees
        .iter()
        .enumerate()
        .map(|(place, tree)| Mount {
            typ: Some(MountType::BIND),
            source: Some(tree.display().to_string()),
            target: Some(format!("/{TREES}/{place}")),
            read_only: Some(reading),
            ..Mount::default()
        })
        .collect()
}

/// The container reaching what `mounts` bring and nothing else: no network, no capability,
/// and nothing of its own to write where it only reads.
fn reaching(owner: &Owner, mounts: Vec<Mount>, reading: bool) -> ContainerCreateBody {
    ContainerCreateBody {
        image: Some(NOTHING.to_owned()),
        cmd: Some(vec![NEVER.to_owned()]),
        labels: Some(HashMap::from([(LABEL.to_owned(), owner.project.clone())])),
        network_disabled: Some(true),
        host_config: Some(HostConfig {
            mounts: Some(mounts),
            network_mode: Some("none".to_owned()),
            cap_drop: Some(vec!["ALL".to_owned()]),
            security_opt: Some(vec!["no-new-privileges:true".to_owned()]),
            readonly_rootfs: Some(reading),
            ..HostConfig::default()
        }),
        ..ContainerCreateBody::default()
    }
}

/// The id of the container `body` describes, created: the image that holds nothing made
/// first where the engine has not got it, and what an interrupted copy left removed first.
async fn held(
    daemon: &Daemon,
    docker: &Docker,
    owner: &Owner,
    body: &ContainerCreateBody,
) -> Result<String, Failure> {
    swept(docker, &owner.project).await;
    let name = named(owner);
    let mut created = created(docker, &name, body).await;
    if answered(&created) == Some(NOT_THERE) {
        emptied(docker)
            .await
            .map_err(|error| daemon.refused(&error))?;
        created = self::created(docker, &name, body).await;
    }
    created.map_err(|error| daemon.refused(&error))
}

/// The id the engine gives the container `body` describes, made under `name`.
async fn created(
    docker: &Docker,
    name: &str,
    body: &ContainerCreateBody,
) -> Result<String, bollard::errors::Error> {
    let options = CreateContainerOptionsBuilder::default().name(name).build();
    docker
        .create_container(Some(options), body.clone())
        .await
        .map(|made| made.id)
}

/// The status the engine refused with, where it refused.
fn answered(asked: &Result<String, bollard::errors::Error>) -> Option<u16> {
    match asked {
        Err(bollard::errors::Error::DockerResponseServerError { status_code, .. }) => {
            Some(*status_code)
        }
        _ => None,
    }
}

/// Make the image that holds nothing, from an archive that holds nothing.
async fn emptied(docker: &Docker) -> Result<(), bollard::errors::Error> {
    let options = CreateImageOptionsBuilder::default()
        .from_src("-")
        .repo(NOTHING)
        .tag("latest")
        .build();
    let nothing = bollard::body_full(Bytes::from(vec![0; ENDING]));
    let mut progress = docker.create_image(Some(options), Some(nothing), None);
    while let Some(step) = progress.next().await {
        step?;
    }
    Ok(())
}

/// Take the container `id` off the engine, and the image it was made from where nothing
/// else is made from it.
async fn let_go(docker: &Docker, id: &str) {
    let options = RemoveContainerOptionsBuilder::default().force(true).build();
    let _ = docker.remove_container(id, Some(options)).await;
    let _ = docker
        .remove_image(NOTHING, None::<RemoveImageOptions>, None)
        .await;
}

/// Hand `taking` what the engine archives of the container `id`.
async fn taken(daemon: &Daemon, docker: &Docker, id: &str, taking: Taking) -> Result<(), Unmoved> {
    let (sending, arriving) = channel(WAITING);
    let reading = tokio::task::spawn_blocking(move || taking(&mut Arriving::from(arriving)));
    let options = DownloadFromContainerOptionsBuilder::default()
        .path(&format!("/{TREES}"))
        .build();
    let mut pieces = docker.download_from_container(id, Some(options));
    let mut refused = None;
    loop {
        let piece = match tokio::time::timeout(daemon.still, pieces.next()).await {
            Ok(None) => break,
            Ok(Some(piece)) => piece.map_err(|error| daemon.refused(&error)),
            Err(_) => Err(stood_still(daemon.still)),
        };
        let piece = piece.map_err(|failure| {
            refused = Some(failure);
            std::io::Error::other("the engine stopped handing over the archive")
        });
        if sending.send(piece).await.is_err() || refused.is_some() {
            break;
        }
    }
    drop(sending);
    let here = settled(reading.await);
    refused.map_or(here, |failure| Err(Unmoved::Engine(failure)))
}

/// Have the engine unpack what `giving` writes into the container `id`.
async fn given(daemon: &Daemon, docker: &Docker, id: &str, giving: Giving) -> Result<(), Unmoved> {
    let (sending, leaving) = channel(WAITING);
    let writing = tokio::task::spawn_blocking(move || {
        let mut out = Leaving::from(sending);
        let given = giving(&mut out).and_then(|()| out.flush());
        if given.is_err() {
            out.cut();
        }
        given
    });
    let options = UploadToContainerOptionsBuilder::default()
        .path("/")
        .copy_uidgid("true")
        .build();
    let moved = Arc::new(AtomicU64::new(0));
    let counted = Arc::clone(&moved);
    let pieces = ReceiverStream::new(leaving).map(move |piece| {
        counted.fetch_add(1, Ordering::Relaxed);
        piece
    });
    let patient = docker.clone().with_timeout(UNBOUNDED);
    let unpacked = tokio::select! {
        done = patient.upload_to_container(id, Some(options), body_try_stream(pieces)) => {
            done.map_err(|error| Unmoved::Engine(daemon.refused(&error)))
        }
        () = standing_still(&moved, daemon.still) => {
            Err(Unmoved::Engine(stood_still(daemon.still)))
        }
    };
    let here = settled(writing.await);
    match (here, unpacked) {
        (Err(Unmoved::Here { reason }), Err(engine)) if reason == GONE => Err(engine),
        (here, unpacked) => here.and(unpacked),
    }
}

/// Return once `moved` has not changed for `still`.
async fn standing_still(moved: &AtomicU64, still: Duration) {
    let mut before = None;
    loop {
        let now = moved.load(Ordering::Relaxed);
        if before == Some(now) {
            return;
        }
        before = Some(now);
        tokio::time::sleep(still).await;
    }
}

/// The failure for an engine that moved nothing for `still`.
fn stood_still(still: Duration) -> Failure {
    Failure::Unreachable {
        reason: format!(
            "it moved nothing of the archive for {} seconds",
            still.as_secs()
        ),
    }
}

/// What a write says once the engine takes no more of the archive.
const GONE: &str = "the engine took no more of the archive";

/// What the work done beside the engine's own came to.
fn settled(done: Result<std::io::Result<()>, tokio::task::JoinError>) -> Result<(), Unmoved> {
    done.map_err(|error| error.to_string())
        .and_then(|done| done.map_err(|error| error.to_string()))
        .map_err(|reason| Unmoved::Here { reason })
}

/// The archive as it arrives from the engine.
struct Arriving {
    pieces: Receiver<std::io::Result<Bytes>>,
    held: Bytes,
}

impl From<Receiver<std::io::Result<Bytes>>> for Arriving {
    fn from(pieces: Receiver<std::io::Result<Bytes>>) -> Self {
        Self {
            pieces,
            held: Bytes::new(),
        }
    }
}

impl Read for Arriving {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        while self.held.is_empty() {
            match self.pieces.blocking_recv() {
                Some(piece) => self.held = piece?,
                None => return Ok(0),
            }
        }
        let next = self.held.split_to(self.held.len().min(into.len()));
        let read = next.len();
        into.iter_mut()
            .zip(&next)
            .for_each(|(to, from)| *to = *from);
        Ok(read)
    }
}

/// The archive on its way to the engine, in pieces.
struct Leaving {
    pieces: Sender<std::io::Result<Bytes>>,
    held: Vec<u8>,
}

impl From<Sender<std::io::Result<Bytes>>> for Leaving {
    fn from(pieces: Sender<std::io::Result<Bytes>>) -> Self {
        Self {
            pieces,
            held: Vec::with_capacity(PIECE),
        }
    }
}

impl Leaving {
    /// End the archive as one that broke off, so the engine does not take what came of it
    /// for the whole.
    fn cut(&self) {
        let _ = self
            .pieces
            .blocking_send(Err(std::io::Error::other("the archive was not finished")));
    }
}

impl Write for Leaving {
    fn write(&mut self, from: &[u8]) -> std::io::Result<usize> {
        self.held.extend_from_slice(from);
        if self.held.len() >= PIECE {
            self.flush()?;
        }
        Ok(from.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if self.held.is_empty() {
            return Ok(());
        }
        let piece = std::mem::replace(&mut self.held, Vec::with_capacity(PIECE));
        self.pieces
            .blocking_send(Ok(Bytes::from(piece)))
            .map_err(|_| std::io::Error::other(GONE))
    }
}

#[cfg(test)]
mod tests;
