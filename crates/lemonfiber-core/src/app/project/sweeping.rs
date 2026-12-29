//! The networks the engine holds for the project that the project no longer declares, and
//! the containers of an egress and of a fence it no longer writes.
//!
//! Compose never takes away a network its file stopped declaring, and one left holding a
//! subnet the project now fixes elsewhere stops the start that would create the new one.
//! So before a start, every network labelled with the project and declared neither by it
//! nor by the operator's overlay is disconnected from whatever is still on it and taken
//! away; a rehearsal names them and takes nothing. Compose cannot take away a container
//! whose service its file stopped declaring either, so before a start, and after a
//! teardown, every container labelled with the project and with the egress of a service
//! declaring egress the project places, which neither it nor the operator's overlay
//! declares, is taken away first, and so is every one labelled with the project, running the
//! image of a fence and named as one, that neither declares; a rehearsal takes none. A
//! network a container held back for want of a fence stands on is left where it is.
//!
//! The pass service's container goes the same way where the project no longer runs one. Any
//! other of a service neither declares is named and left, on the network it runs on.

mod egresses;
mod fences;
mod left_over;

pub(super) use fences::standing_unfenced;

use crate::model::LeftOver;
use crate::ports::docker::Container;
use crate::topology::Topology;

use super::super::Ctx;

/// The networks and the containers of egresses and fences a start would take away.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Sweep {
    /// Each network, by the engine's name.
    pub(crate) networks: Vec<String>,
    /// Each container of an egress or a fence the project no longer writes, by the engine's
    /// identifier.
    pub(crate) unwritten: Vec<String>,
    /// Each container of a pass service the project no longer runs, by the engine's
    /// identifier, with every network only it stands on.
    pub(crate) passes: Passes,
    /// Each other container of a service neither the project nor the overlay declares.
    pub(crate) left_over: Vec<LeftOver>,
}

/// What is left of a pass service the project no longer runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Passes {
    /// Each of its containers, by the engine's identifier.
    containers: Vec<String>,
    /// Each network the project no longer declares that nothing else runs on, by the
    /// engine's name.
    networks: Vec<String>,
}

/// What the operator's overlay declares: its services and its networks, none where there
/// is none or it cannot be read.
async fn theirs(ctx: &Ctx) -> (Vec<String>, Vec<String>) {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        return (Vec::new(), Vec::new());
    };
    ctx.seams
        .filesystem
        .read(&crate::overlay::at(env))
        .await
        .map(|text| {
            (
                crate::project::overlay::named(&text),
                crate::project::overlay::networks(&text),
            )
        })
        .unwrap_or_default()
}

/// The networks the engine holds for this project that neither `topology` nor the
/// operator's overlay declares, and each container of an egress `topology` no longer places
/// beside a service declaring egress it places and of a fence it places nowhere; and what
/// is left of a pass service and of any other service neither declares. A network one of
/// these runs on is left to it. An engine that will not say holds none this could name.
///
/// The container a copy of a service's files that was cut off left goes at once.
pub(crate) async fn swept(ctx: &Ctx, topology: &Topology) -> Sweep {
    if !ctx.dry_run {
        let _ = ctx.seams.trees.swept(&ctx.settings.project).await;
    }
    let (services, networks) = theirs(ctx).await;
    let held = ctx
        .seams
        .networks
        .networks(&ctx.settings.project)
        .await
        .unwrap_or_default();
    let standing = standing_unfenced(ctx, topology).await;
    let containers = listed(ctx).await;
    let unwritten = unwritten(ctx, &containers, topology, &services).await;
    let (passes, others) = left(ctx, &containers, topology, (&services, &unwritten)).await;
    let stale: Vec<_> = held
        .into_iter()
        .filter(|network| {
            !topology.networks.contains_key(&network.declared)
                && !networks.contains(&network.declared)
                && !standing.contains(&network.name)
                && !left_over::stood_on(network, &others, topology)
        })
        .collect();
    let (after, before): (Vec<_>, Vec<_>) = stale
        .into_iter()
        .partition(|network| left_over::stood_on(network, &passes, topology));
    let networks: Vec<String> = before.into_iter().map(|network| network.name).collect();
    Sweep {
        left_over: others
            .into_iter()
            .map(|container| left_over::named(ctx, container, &networks))
            .collect(),
        passes: Passes {
            containers: identified(&passes),
            networks: after.into_iter().map(|network| network.name).collect(),
        },
        networks,
        unwritten,
    }
}

/// Every container the engine holds for the project: none where it will not say.
async fn listed(ctx: &Ctx) -> Vec<Container> {
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    listed.unwrap_or_default()
}

/// The engine's identifier of each of `containers`.
fn identified(containers: &[&Container]) -> Vec<String> {
    containers.iter().map(|one| one.id.clone()).collect()
}

/// Each of `containers` of a service that neither `topology` nor `theirs` declares and that
/// is none of `unwritten`: those of the pass service, then every other.
async fn left<'a>(
    ctx: &Ctx,
    containers: &'a [Container],
    topology: &Topology,
    (theirs, unwritten): (&[String], &[String]),
) -> (Vec<&'a Container>, Vec<&'a Container>) {
    let left: Vec<&Container> = left_over::of(ctx, containers, topology, theirs)
        .into_iter()
        .filter(|container| !unwritten.contains(&container.id))
        .collect();
    if left.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let published = fences::images(ctx, Some(crate::IMAGE)).await;
    left.into_iter()
        .partition(|container| left_over::passes(container, &published))
}

/// Each container of an egress or a fence `topology` no longer places among `containers`,
/// leaving each service `theirs` names.
async fn unwritten(
    ctx: &Ctx,
    containers: &[Container],
    topology: &Topology,
    theirs: &[String],
) -> Vec<String> {
    let mut unwritten = egresses::of(ctx, containers, topology, theirs);
    unwritten.extend(fences::of(ctx, containers, topology, theirs).await);
    unwritten
}

/// Each container left over that neither `topology` nor the operator's overlay declares and
/// no start takes away.
pub(crate) async fn strays(ctx: &Ctx, topology: &Topology) -> Vec<LeftOver> {
    swept(ctx, topology).await.left_over
}

/// Take away each container of an egress, a fence or a pass service `topology` no longer
/// places, once a teardown has run, so nothing it left keeps the project's networks held.
pub(crate) async fn unwritten_taken_down(ctx: &Ctx, topology: &Topology) {
    let (services, _) = theirs(ctx).await;
    let containers = listed(ctx).await;
    let mut gone = unwritten(ctx, &containers, topology, &services).await;
    let (passes, _) = left(ctx, &containers, topology, (&services, &gone)).await;
    gone.extend(identified(&passes));
    taken_away(ctx, &gone).await;
}

impl Sweep {
    /// Every network this takes away, by the engine's name.
    pub(crate) fn taken(&self) -> impl Iterator<Item = &String> {
        self.networks.iter().chain(&self.passes.networks)
    }

    /// The same, leaving what is left of a pass service where it is: what is swept while a
    /// start may still be refused.
    pub(crate) fn sparing_passes(self) -> Self {
        Self {
            passes: Passes::default(),
            ..self
        }
    }

    /// What taking away a pass service's container means for the household, in words, where
    /// this takes one: `why` this start runs none.
    pub(crate) fn unwatched(&self, why: Option<&str>) -> Option<String> {
        let why = why.unwrap_or("nothing here guards the household's streams");
        (!self.passes.containers.is_empty()).then(|| {
            format!(
                "Live TV does not play in a web browser for now. lemonfiber's pass service \
                 checks who may watch it, and this start could not run it: {why}. The one that \
                 still ran from before is taken away. Live TV in a browser comes back with the \
                 next start that can run it."
            )
        })
    }

    /// Take every one of them away, the containers first, saying each that would not go
    /// and why.
    pub(crate) async fn taken_away(&self, ctx: &Ctx) {
        taken_away(ctx, &self.unwritten).await;
        taken_away(ctx, &self.passes.containers).await;
        for network in self.taken() {
            if let Err(why) = ctx.seams.networks.removed(network).await {
                ctx.narrator
                    .say(&format!(
                        "a network the project no longer declares could not be taken away: \
                         {network}: {why}"
                    ))
                    .await;
            }
        }
    }
}

/// Take each of `containers` away, saying each that would not go and why.
async fn taken_away(ctx: &Ctx, containers: &[String]) {
    for container in containers {
        let mut command = ctx.settings.docker.command();
        command.extend(["rm".to_owned(), "--force".to_owned(), container.clone()]);
        let why = match ctx.seams.runner.run(&command).await {
            Ok(output) if output.succeeded() => continue,
            Ok(refused) => refused.stderr.trim().to_owned(),
            Err(failure) => failure.to_string(),
        };
        ctx.narrator
            .say(&format!(
                "a container lemonfiber no longer runs could not be taken away: {container}: \
                 {why}"
            ))
            .await;
    }
}
