//! Reaching the container engine's own API.
//!
//! Translation, and no decisions. What the engine reports becomes the port's
//! vocabulary here; what any of it *means* is decided in `crate::docker`, where
//! a test can drive it without a daemon.
//!
//! The client is built on first use rather than at construction, for two
//! reasons that turn out to be the same reason. The engine's API version has to
//! be agreed with the daemon before anything is asked of it, and that agreement
//! is itself a request — so a constructor that could not fail would have to
//! guess a version, and one that could fail would make an absent daemon a
//! startup error rather than the ordinary, recoverable condition it is. An
//! operator whose Docker Desktop is still starting runs `lemonfiber config
//! show` and expects an answer.
//!
//! Streams become channels here. See `.docs/architecture/ports-and-adapters.md`
//! for why the port says `Receiver`, and `.docs/architecture/engine-api.md` for
//! what the engine is asked and how the answers are tested.

use std::collections::HashMap;
use std::path::Path;

use async_trait::async_trait;
use bollard::models::ContainerSummary;
use bollard::query_parameters::{
    ListContainersOptionsBuilder, ListImagesOptions, LogsOptionsBuilder, StatsOptionsBuilder,
};
use bollard::Docker;
use tokio::sync::mpsc::{channel, Receiver, Sender};
use tokio::sync::OnceCell;
use tokio_stream::StreamExt as _;

use lemonfiber_ports::docker::{
    Container, Destination, Engine, ExecOutput, Failure, Image, Images, Lifecycle, Locations,
    LogLine, LogQuery, Mount, Presence, Reach, Start, Stats, Stream, Target,
};
use lemonfiber_ports::program::Unran;
use lemonfiber_ports::serving::{Answering, Network, Serve, Served, Serving, StandIn, Standing};

pub mod context;
mod exec;
mod images;
mod mounts;
mod networks;
mod presence;
mod program;
mod refusal;
mod serving;
mod ssh;
mod standing_in;
mod translate;
mod volumes;

use translate::{describe, sampled, split_timestamp};

/// How many observations may queue before the producer waits.
///
/// A reader that has stopped reading should slow its producer down rather than
/// grow a buffer without limit: the alternative to a bounded channel is a log
/// viewer that consumes memory for as long as it is scrolled back.
const BACKLOG: usize = 256;

/// The label Compose puts on every container it creates, naming the project.
const PROJECT_LABEL: &str = "com.docker.compose.project";

/// The label naming the service a container implements.
const SERVICE_LABEL: &str = "com.docker.compose.service";

/// The container engine this run operates, reached over its own API.
///
/// Built from the target rather than from the environment, and that is the whole
/// point of it: the same value builds the Compose invocation, so the reads and the
/// writes cannot be aimed at different machines. An adapter that read `DOCKER_HOST`
/// for itself would be a second opinion about which machine this is, and the two
/// only disagree where it matters most — a remote context, where the reads came
/// from the laptop and the writes went to the server.
#[derive(Debug)]
pub struct Daemon {
    target: Target,
    client: OnceCell<Docker>,
}

impl Daemon {
    /// The engine this machine is configured to talk to.
    #[must_use]
    pub fn local() -> Self {
        Self::reaching(Target::local())
    }

    /// The engine this run is pointed at.
    ///
    /// The seam a remote context arrives through. Taking the resolved target rather
    /// than resolving one here is what keeps a single answer for the whole run.
    #[must_use]
    pub fn reaching(target: Target) -> Self {
        Self {
            target,
            client: OnceCell::new(),
        }
    }

    /// The engine listening on a particular socket.
    ///
    /// How a test points the adapter at an engine it wrote itself.
    #[must_use]
    pub fn at(socket: &Path) -> Self {
        Self::reaching(Target::socket(&socket.display().to_string()))
    }

    /// What a refusal from this engine means, given which engine it is.
    ///
    /// A local daemon has one way of being unavailable and a remote one has four,
    /// so where the engine is decides what its silence means. Asked of the daemon
    /// rather than of a free function because the target is the half of the question
    /// the error does not carry.
    fn refused(&self, error: &bollard::errors::Error) -> Failure {
        failed(&self.target, error)
    }

    /// The connected client, built and version-matched on first use.
    ///
    /// A failure is not remembered. The daemon being down is a condition that
    /// ends, and an adapter that cached the first refusal would keep reporting
    /// it long after Docker Desktop finished starting.
    async fn client(&self) -> Result<&Docker, Failure> {
        let target = &self.target;
        self.client
            .get_or_try_init(|| async {
                let docker = connect(target)?;

                // Asking the daemon its version settles two things for one
                // request: which API generation is in play, and whether there
                // is a daemon at all — so an absent engine is reported as
                // absent rather than as whatever the first real call failed to
                // decode. See the client library's note in
                // `.docs/architecture/engine-api.md` on what it does with the
                // answer today.
                match tokio::time::timeout(ANSWERS, docker.negotiate_version()).await {
                    Ok(answered) => answered.map_err(|error| failed(target, &error)),
                    Err(_) => Err(refusal::classify(target, &unanswered())),
                }
            })
            .await
    }

    /// Every container Compose created for this project, running or not.
    ///
    /// Filtered by label at the engine rather than here, so a machine running
    /// several stacks does not send nineteen containers over the socket to have
    /// eighteen of them discarded.
    async fn containers(&self, project: &str) -> Result<Vec<ContainerSummary>, Failure> {
        let mut filters = HashMap::new();
        filters.insert(
            "label".to_owned(),
            vec![format!("{PROJECT_LABEL}={project}")],
        );

        let options = ListContainersOptionsBuilder::default()
            .all(true)
            .filters(&filters)
            .build();

        self.client()
            .await?
            .list_containers(Some(options))
            .await
            .map_err(|error| self.refused(&error))
    }

    /// Every container on this machine, whatever project it belongs to and whether
    /// or not it belongs to one.
    ///
    /// Unfiltered, unlike [`Self::containers`], because the question it answers is
    /// about the machine rather than about this stack: an image is shared exactly
    /// when something outside the project is built on it, and a list narrowed to the
    /// project could never report that.
    ///
    /// Handed the client rather than asking for one. Its only caller is already
    /// holding it, and the connection is settled once and kept — so asking again
    /// could only ever succeed, which would leave a refusal here that nothing can
    /// reach and therefore nothing has ever checked.
    async fn every_container(&self, docker: &Docker) -> Result<Vec<ContainerSummary>, Failure> {
        let options = ListContainersOptionsBuilder::default().all(true).build();

        docker
            .list_containers(Some(options))
            .await
            .map_err(|error| self.refused(&error))
    }
}

#[async_trait]
impl Locations for Daemon {
    async fn located(&self, path: &Path) -> Result<Presence, Failure> {
        presence::looked(self, path).await
    }

    async fn mounted(&self, container: &str) -> Result<Option<Vec<Mount>>, Failure> {
        mounts::inspected(self, container).await
    }
}

#[async_trait]
impl lemonfiber_ports::program::Program for Daemon {
    async fn run(
        &self,
        run: &lemonfiber_ports::program::Run,
    ) -> Result<lemonfiber_ports::program::Ran, Unran> {
        program::ran(self, run).await
    }
}

#[async_trait]
impl Serving for Daemon {
    async fn serve(&self, serve: &Serve) -> Result<Served, Unran> {
        serving::served(self, serve).await
    }

    async fn network(&self) -> Result<Network, Unran> {
        serving::networked(self).await
    }

    async fn on(&self, network: &Network, serve: &Serve) -> Result<Served, Unran> {
        serving::on(self, network, serve).await
    }

    async fn network_removed(&self, network: &Network) {
        serving::network_removed(self, network).await;
    }

    async fn beside(&self, served: &Served, serve: &Serve) -> Result<Served, Unran> {
        serving::beside(self, served, serve).await
    }

    async fn standing(&self, served: &Served) -> Result<Standing, Unran> {
        serving::standing(self, served).await
    }

    async fn log(&self, served: &Served, lines: usize) -> String {
        serving::logged(self, served, lines).await
    }

    async fn checked(&self, served: &Served) -> String {
        serving::checked(self, served).await
    }

    async fn removed(&self, served: &Served) {
        serving::removed(self, served).await;
    }

    async fn stand_in(&self, stand_in: &StandIn) -> Result<Box<dyn Answering>, Unran> {
        standing_in::stood_in(self, stand_in).await
    }
}

#[async_trait]
impl Images for Daemon {
    async fn images(&self) -> Result<Vec<Image>, Failure> {
        let docker = self.client().await?;
        let listed = docker
            .list_images(None::<ListImagesOptions>)
            .await
            .map_err(|error| self.refused(&error))?;

        Ok(images::correlate(
            listed,
            &self.every_container(docker).await?,
        ))
    }

    async fn identified(&self, reference: &str) -> Result<Option<String>, Failure> {
        identified(self, reference).await
    }

    async fn started(&self, reference: &str, pull: bool) -> Result<Option<Start>, Failure> {
        started(self, reference, pull).await
    }

    async fn kept_at(&self) -> Result<Option<String>, Failure> {
        let docker = self.client().await?;
        let info = docker.info().await.map_err(|error| self.refused(&error))?;
        Ok(info.docker_root_dir.filter(|root| !root.is_empty()))
    }
}

/// The engine's id for the image `reference` names on `daemon`'s machine, or none where it
/// names none there.
async fn identified(daemon: &Daemon, reference: &str) -> Result<Option<String>, Failure> {
    Ok(inspected(daemon, reference)
        .await?
        .and_then(|inspected| inspected.id))
}

/// How a container of the image `reference` names starts, pulling the image first where the
/// engine holds none and `pull`; none where it holds none still.
async fn started(daemon: &Daemon, reference: &str, pull: bool) -> Result<Option<Start>, Failure> {
    let mut held = inspected(daemon, reference).await?;
    if held.is_none() && pull {
        volumes::pulled(daemon.client().await?, reference)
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
    daemon: &Daemon,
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

/// How long a request may take before the engine counts as unreachable.
const TIMEOUT: u64 = 30;

/// How long the engine has to say which version it speaks before it counts as not
/// there: a running daemon answers at once, and a socket that accepts and never
/// answers would otherwise hold every caller for the whole request timeout.
const ANSWERS: std::time::Duration = std::time::Duration::from_secs(5);

/// What an engine that never said which version it speaks is reported as.
fn unanswered() -> String {
    format!(
        "the container engine did not answer within {} seconds",
        ANSWERS.as_secs()
    )
}

/// Build a client for wherever this run's engine is.
///
/// One arm per transport. An `ssh://` endpoint is read into its destination by the
/// same reading the refusal below makes, and every other endpoint is handed to the
/// client library whole.
///
/// An endpoint nothing here can drive is refused before a connection is attempted,
/// which is the property the whole target exists for. Reaching for it anyway and
/// failing would leave the Compose half of the run still pointed at the same place
/// and perfectly able to change it.
fn connect(target: &Target) -> Result<Docker, Failure> {
    if let Some(refusal) = target.refusal() {
        return Err(refusal);
    }
    let built = match &target.reach {
        Reach::Socket(endpoint) | Reach::Pipe(endpoint) => {
            Docker::connect_with_local(endpoint, TIMEOUT, bollard::API_DEFAULT_VERSION)
        }
        Reach::Tcp(endpoint) => {
            Docker::connect_with_http(endpoint, TIMEOUT, bollard::API_DEFAULT_VERSION)
        }
        Reach::Ssh(endpoint) => {
            ssh::connected(ssh::PROGRAM, &Destination::within(endpoint)?, TIMEOUT)
        }
        // This machine's own conventions, which is what is left once the refusal
        // above has taken the two endpoints that have no transport.
        Reach::Local | Reach::Beyond(_) | Reach::Missing(_) => {
            Docker::connect_with_local_defaults()
                .map(|docker| docker.with_timeout(std::time::Duration::from_secs(TIMEOUT)))
        }
    };
    built.map_err(|error| refusal::classify(target, &wording(&error)))
}

/// What a failure from this engine's client means: a missing `ssh` by name, anything else by what the transport said.
fn failed(target: &Target, error: &bollard::errors::Error) -> Failure {
    ssh::missing(error).unwrap_or_else(|| refusal::classify(target, &wording(error)))
}

/// Everything the transport said about a failure, causes included.
///
/// A daemon that answered keeps its own message: its wording is written for
/// somebody holding a terminal, and wrapping it in a transport description only
/// buries the sentence worth reading.
///
/// Everything else is read through its whole chain of causes, because that is where
/// the condition actually is. A connection failure arrives as one outer variant
/// whatever went wrong, and only the sentence at the bottom says whether a name went
/// nowhere, a port declined, or a key was refused.
fn wording(error: &bollard::errors::Error) -> String {
    if let bollard::errors::Error::DockerResponseServerError { message, .. } = error {
        return message.clone();
    }
    chained(error)
}

/// An error and everything under it, in order, without repeating itself.
///
/// Written over the standard trait rather than over the client library's own type,
/// which is what lets every shape of chain be driven here: one that quotes its cause
/// verbatim — the transparent wrappers do, and appending it again would say the same
/// sentence twice — and one that does not, which is where the condition finally
/// appears. A real chain of the second kind takes a socket to produce, so the thing
/// that decides is separated from the thing that needs one.
fn chained(error: &dyn std::error::Error) -> String {
    let mut said = error.to_string();
    let mut cause = error.source();
    while let Some(under) = cause {
        let next = under.to_string();
        if !said.contains(&next) {
            said.push_str(": ");
            said.push_str(&next);
        }
        cause = under.source();
    }
    said
}

/// Any refusal from a daemon that has already answered once.
///
/// The engine being there and declining is one question however far away it is, so
/// this stays the one answer for it. Which machine it was is decided at connection,
/// where the distinctions are, and a mid-stream chunk that stops arriving is not
/// evidence about a host name.
fn unreachable(error: &bollard::errors::Error) -> Failure {
    Failure::Unreachable {
        reason: wording(error),
    }
}

#[async_trait]
impl Engine for Daemon {
    async fn list(&self, project: &str) -> Result<Vec<Container>, Failure> {
        Ok(self
            .containers(project)
            .await?
            .into_iter()
            .map(describe)
            .collect())
    }

    async fn exec(&self, container: &str, argv: &[String]) -> Result<ExecOutput, Failure> {
        exec::executed(self, container, argv).await
    }

    async fn stats(&self, project: &str) -> Result<Receiver<(String, Stats)>, Failure> {
        sampling(self, project).await
    }

    async fn logs(
        &self,
        project: &str,
        services: &[String],
        query: LogQuery,
    ) -> Result<Receiver<LogLine>, Failure> {
        read(self, project, services, query).await
    }
}

/// One sampling task per running container, feeding one channel.
async fn sampling(daemon: &Daemon, project: &str) -> Result<Receiver<(String, Stats)>, Failure> {
    // The connection first, and what to ask it about second. The order is the whole
    // of what makes both refusals reachable: the connection is settled once and kept,
    // so reaching for it *after* a listing has already succeeded is a refusal nothing
    // can produce — and one nothing can produce is one nothing has checked.
    let docker = daemon.client().await?.clone();
    let containers = daemon.containers(project).await?;
    let (sender, receiver) = channel(BACKLOG);

    // A container that is not running is not using anything, and asking it
    // how busy it is would be one open stream per stopped service.
    for described in containers.into_iter().map(describe) {
        if described.lifecycle == Lifecycle::Running {
            tokio::spawn(sample_into(docker.clone(), described, sender.clone()));
        }
    }

    Ok(receiver)
}

/// One reading task per named container, feeding one channel.
async fn read(
    daemon: &Daemon,
    project: &str,
    services: &[String],
    query: LogQuery,
) -> Result<Receiver<LogLine>, Failure> {
    // The connection first, for the reason the sampling beside this one takes them in
    // that order.
    let docker = daemon.client().await?.clone();
    let containers = daemon.containers(project).await?;
    let (sender, receiver) = channel(BACKLOG);

    // Stopped services are included: their scrollback is usually the reason
    // the operator opened the log viewer at all.
    for described in containers.into_iter().map(describe) {
        if services.is_empty() || services.contains(&described.service) {
            tokio::spawn(read_into(docker.clone(), described, query, sender.clone()));
        }
    }

    Ok(receiver)
}

/// Sample one container until the reader goes away.
///
/// One task per container rather than one loop over all of them: a service
/// whose stream stalls then delays its own panel and nothing else.
async fn sample_into(docker: Docker, container: Container, sender: Sender<(String, Stats)>) {
    let options = StatsOptionsBuilder::default().stream(true).build();
    let mut samples = std::pin::pin!(docker.stats(&container.id, Some(options)));

    // A closed channel is the reader having moved on, which is ordinary — the
    // panel was closed. Stopping quietly is the whole handling it needs.
    while let Some(Ok(sample)) = samples.next().await {
        let observed = (container.service.clone(), sampled(&sample));
        if sender.send(observed).await.is_err() {
            break;
        }
    }
}

/// Read one container's output until it ends or the reader goes away.
async fn read_into(docker: Docker, container: Container, query: LogQuery, sender: Sender<LogLine>) {
    let options = LogsOptionsBuilder::default()
        .stdout(true)
        .stderr(true)
        .timestamps(true)
        .follow(query.follow)
        .tail(&query.tail.to_string())
        .build();

    let mut chunks = std::pin::pin!(docker.logs(&container.id, Some(options)));
    // The reader going away is watched for as well as the next chunk. A followed
    // container that has gone quiet sends nothing to fail to deliver, so noticing
    // only on a send would hold the engine's connection open for as long as it
    // stayed quiet.
    while let Some(Ok(chunk)) = tokio::select! {
        next = chunks.next() => next,
        () = sender.closed() => None,
    } {
        let stream = match &chunk {
            bollard::container::LogOutput::StdErr { .. } => Stream::Stderr,
            _ => Stream::Stdout,
        };

        // One engine chunk is not one line. Splitting here rather than at the
        // reader means every consumer gets lines, and none of them reimplements
        // the splitting.
        //
        // A reader that leaves part-way through a chunk is noticed at the top of the
        // loop, where `closed` then answers at once; the rest of the chunk's lines
        // fail to send without waiting on anything.
        let text = chunk.to_string();
        for line in text.lines() {
            let (stamped, line) = split_timestamp(line);
            let sending = LogLine {
                service: container.service.clone(),
                stream,
                stamped,
                line,
            };
            let _delivered = sender.send(sending).await;
        }
    }
}

#[cfg(test)]
mod tests;
