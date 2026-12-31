//! The containers a start creates again, and every other container of the project brought
//! onto the networks its service joins where it runs.
//!
//! The program running the project creates a container again whenever its service's networks
//! change, so a start tells it to create only what is missing and decides itself what goes
//! first. Each service's digest is read from the project as written: its entry apart from what
//! orders and selects services and the networks it joins, each overlay's entry for it the same,
//! and every secrets file it names. Each is written into the project's labels file, so a
//! container created now is labelled with it. A container the start reaches goes where its
//! label differs, the image its service names is another one here than the one it runs, it was
//! on a network created again, or it is stopped and tied to a network of the project the engine
//! holds no longer, which the engine would refuse to start it on, so the start creates it
//! again. Every other container is connected to each network its service joins and disconnected
//! from each network of the project it no longer joins, and one the engine would not connect or
//! disconnect goes as well where the start reaches it. One keeping a firewall for what runs
//! inside its network may let in only the networks it was on when it started, so it joins
//! another by being created again, with everything inside it: once for a start that installs
//! several parts, after the last of them. A container on networks of its own whose service now
//! joins none, run inside another's network or held back, is left on them until a start reaches
//! it. A service's digest takes in that of each service it runs inside the network of, and a
//! container running inside the network of one that goes goes too, so none is left on a
//! namespace that went. Each image such a start needs that is not here is fetched before any
//! container is taken away, so one a registry refuses leaves them all as they are. Where one
//! cannot be fetched, or a container cannot be taken away, the start is refused.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use lemonfiber_ports::docker::{Container, Endpoint, Joining, Lifecycle, ENTRY_LABEL};

use super::super::Ctx;
use super::handing::{aimed, obeyed, recreated};
use crate::error::Problem;
use crate::model::{LeftOut, Uncarried};
use crate::ports::digest::sha256;
use crate::stack::compose::Action;

mod again;
mod fetching;
mod inside;
mod severed;
pub(crate) use again::{restarted_by, Act};
pub(super) use fetching::fetched;
pub(crate) use inside::{insiders_carried, running_with_insiders, with_running_insiders};
pub(super) use inside::{placed_inside, Placing};
pub(crate) use severed::{created_anew, let_go, loose};
pub(super) use severed::{stopped, unasked};

/// What the project as written wants of one service.
#[derive(Debug, Default)]
struct Wanted {
    /// The digest of what its container is created from.
    digest: String,
    /// Each network it joins.
    networks: Vec<crate::project::document::Joined>,
    /// Each service it waits for.
    depends: Vec<String>,
    /// The image it runs, as the project names it.
    image: Option<String>,
    /// The service whose network it runs inside.
    inside: Option<String>,
    /// Whether it is a fence handed the subnet of each network it joins, whose rules refuse
    /// a network it joins later.
    handed: bool,
    /// Whether another runs inside its network and it holds the capability to keep a firewall
    /// of its own there, which may let in only the networks it was on when it started.
    walled: bool,
}

/// What a start does with the containers the project holds.
#[derive(Debug, Default)]
struct Converged {
    /// Each service whose container the start creates again itself.
    gone: Vec<String>,
    /// Each fence the start does not reach that now joins a network it was not handed, each
    /// service there keeping a firewall for another that joins one it is not on, and every
    /// service running inside it, but those not running.
    unreached: Vec<String>,
    /// Each service keeping a firewall for another that is created again to join a network.
    rebuilt: Vec<String>,
}

/// Bring every container of the project onto its service's networks, take away first each
/// one a start of `scope`, or of everything where `scope` is empty, creates again, by
/// running the command `removing` builds for those services, and label what it creates; then
/// create again each running fence outside that reach that now joins a network it was not
/// handed, and each service there keeping a firewall for another that joins a network it is
/// not on, with the services running inside it.
///
/// # Errors
///
/// Where an image of those containers, or of another service of `scope`, is not here and could
/// not be fetched, which leaves every container as it was; and where the containers to be
/// created again could not be taken away, or those of such a fence could not be created again.
pub(crate) async fn renewed(
    ctx: &Ctx,
    scope: &[String],
    displaced: &[String],
    removing: impl FnOnce(Vec<String>) -> Vec<String>,
) -> Result<(), Box<Problem>> {
    let Converged {
        gone,
        unreached,
        rebuilt,
    } = converged(ctx, scope, displaced).await;
    let going = [gone.as_slice(), unreached.as_slice()].concat();
    if !going.is_empty() {
        fetched(ctx, &going, scope).await?;
    }
    let starting: Vec<String> = reached(&read(ctx), scope)
        .into_iter()
        .map(str::to_owned)
        .collect();
    let staying = carried(ctx, &going, &starting).await;
    let leaving = |services: Vec<String>| -> Vec<String> {
        services
            .into_iter()
            .filter(|service| !staying.contains(service))
            .collect()
    };
    let (gone, unreached, rebuilt) = (leaving(gone), leaving(unreached), leaving(rebuilt));
    if gone.is_empty() && unreached.is_empty() {
        return Ok(());
    }
    for guard in &rebuilt {
        ctx.narrator.say(&rebuilding(guard)).await;
    }
    severed::said(ctx, &gone).await;
    if !gone.is_empty() {
        taken_away(ctx, &gone, removing).await?;
    }
    if unreached.is_empty() {
        return Ok(());
    }
    recreated(ctx, &unreached).await
}

/// Take away the containers of `services`, which are to be created again, by running the
/// command `removing` builds: but where one has a volume nobody named that the project has no
/// directory for, Compose creates it again itself, with each service whose network it runs
/// inside that goes too or has no container, since only then the new container is handed the volume.
///
/// # Errors
///
/// Where Compose did not.
pub(super) async fn taken_away(
    ctx: &Ctx,
    services: &[String],
    removing: impl FnOnce(Vec<String>) -> Vec<String>,
) -> Result<(), Box<Problem>> {
    let mounts = |service: &str| {
        let own = super::mounted(ctx, service);
        [own, super::overlaid(ctx, service)].concat()
    };
    let keeping = super::keeping(ctx, services, &mounts).await;
    let keeping = with_hosts(&read(ctx), keeping.into_iter().collect());
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let held = listed.unwrap_or_default();
    let missing = keeping
        .iter()
        .filter(|one| !services.contains(one) && !held.iter().any(|held| held.service == **one));
    let (mut renewed, removed): (Vec<String>, Vec<String>) = services
        .iter()
        .cloned()
        .partition(|service| keeping.contains(service));
    if !removed.is_empty() {
        obeyed(ctx, &removed, &removing(removed.clone())).await?;
    }
    if renewed.is_empty() {
        return Ok(());
    }
    renewed.extend(missing.cloned());
    let renewing = aimed(ctx, &renewed, &Action::Renew(renewed.clone()));
    obeyed(ctx, &renewed, &renewing).await
}

/// `services`, and each service whose network one of them runs inside.
fn with_hosts(
    wanted: &BTreeMap<String, Wanted>,
    mut services: BTreeSet<String>,
) -> BTreeSet<String> {
    let mut inside: Vec<String> = services.iter().cloned().collect();
    while let Some(service) = inside.pop() {
        let host = wanted.get(&service).and_then(|one| one.inside.clone());
        inside.extend(host.filter(|host| services.insert(host.clone())));
    }
    services
}

/// Each of `services`, whose containers are to be created again, but those whose containers
/// stay since what they keep in volumes nobody named could not be carried over, each said.
pub(super) async fn movable(ctx: &Ctx, services: Vec<String>) -> Vec<String> {
    if services.is_empty() {
        return services;
    }
    let staying = carried(ctx, &services, &[]).await;
    let (left, movable): (Vec<String>, Vec<String>) = services
        .into_iter()
        .partition(|service| staying.contains(service));
    for service in &left {
        ctx.narrator.say(&left_as_it_is(service)).await;
    }
    movable
}

/// What is said of `service`, whose container is not created again.
fn left_as_it_is(service: &str) -> String {
    format!(
        "{service} is not created again: files in a Docker volume without a name could not be \
         copied out of it first. lemonfiber up says why"
    )
}

/// Carry over what the containers of `going`, and those that are gone of `starting`, kept in
/// volumes nobody named: into what the project as written mounts there, or into the service's
/// own tree where the image it names makes no volume there.
async fn copied(
    ctx: &Ctx,
    wanted: &BTreeMap<String, Wanted>,
    (going, starting): (&[String], &[String]),
) -> crate::model::CarriedOver {
    let mut homes: BTreeMap<&str, Vec<super::Mounting>> = BTreeMap::new();
    for service in going {
        let own = super::mounted(ctx, service);
        let image = wanted.get(service).and_then(|one| one.image.as_deref());
        let handed = ctx.seams.engine_volumes.declared(image.unwrap_or_default());
        let mut handed = handed.await.unwrap_or_default();
        let theirs = super::overlaid(ctx, service).into_iter();
        handed.extend(theirs.map(|one| one.at.into()));
        if let Ok(own) = super::homes(ctx, service, (own, &handed)).await {
            homes.insert(service, own);
        }
    }
    let mounts = |service: &str| {
        let own = homes.get(service).cloned();
        own.unwrap_or_else(|| super::mounted(ctx, service))
    };
    let mut over = super::carried_over(ctx, (going, starting), &mounts).await;
    for one in &mut over.carried {
        let read = super::mounted(ctx, &one.service);
        one.unread = !read.iter().any(|own| Path::new(&one.to) == own.from);
    }
    over
}

/// [`copied`], and what it came to on record: each service whose files could not be, and each
/// whose network one of them runs inside, whose containers stay as they are.
async fn carried(ctx: &Ctx, going: &[String], starting: &[String]) -> BTreeSet<String> {
    let wanted = read(ctx);
    let mut over = copied(ctx, &wanted, (going, starting)).await;
    let reached = [going, starting].concat();
    over.adrift = super::adrift(ctx, &super::sparing::empty(ctx, &reached)).await;
    let refused = over.uncarried.iter().map(|one| one.service.clone());
    let staying = with_hosts(&wanted, refused.collect());
    over.left_out = left_out(ctx, &wanted, going, std::mem::take(&mut over.uncarried)).await;
    if let Err(why) = super::left_out::noted(ctx, &reached, &over.left_out).await {
        ctx.narrator.say(&unnoted(&why.summary)).await;
    }
    ctx.carrying.noted(over);
    staying
}

/// What is said where what a start left out could not be written down, for `why`.
fn unnoted(why: &str) -> String {
    format!("what this start left out is not on record, so status will not name it: {why}")
}

/// Each of `refused`, with each service that stays as it is or is not started because of one:
/// a host that would be created again under one that stays, and a service without a container
/// that would run inside the network of one no start creates, which Compose fails a whole
/// start for.
async fn left_out(
    ctx: &Ctx,
    wanted: &BTreeMap<String, Wanted>,
    going: &[String],
    refused: Vec<Uncarried>,
) -> Vec<LeftOut> {
    if refused.is_empty() {
        return Vec::new();
    }
    let mut absent = ctx.carrying.absent();
    let mut left: Vec<LeftOut> = refused
        .into_iter()
        .map(|one| LeftOut {
            runs_on: !absent.contains(&one.service),
            service: one.service,
            wants: crate::model::Wanted::Files {
                why: one.why,
                remedy: one.remedy,
            },
        })
        .collect();
    let mut at = 0;
    while let Some(one) = left.get(at).cloned() {
        let host = wanted.get(&one.service).and_then(|it| it.inside.clone());
        let host = host.filter(|host| one.runs_on && going.contains(host));
        if let Some(host) = host.filter(|host| !left.iter().any(|it| it.service == *host)) {
            left.push(LeftOut {
                service: host,
                runs_on: true,
                wants: crate::model::Wanted::Within {
                    service: one.service,
                },
            });
        }
        at += 1;
    }
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let containers = listed.unwrap_or_default();
    loop {
        let next = wanted.iter().find_map(|(service, one)| {
            let host = one.inside.as_ref().filter(|host| absent.contains(*host))?;
            let is_there = containers.iter().any(|held| held.service == *service);
            (!absent.contains(service) && !is_there).then_some((service, host))
        });
        let Some((service, host)) = next else {
            return left;
        };
        ctx.carrying.left_out(service);
        absent.insert(service.clone());
        left.push(LeftOut {
            service: service.clone(),
            runs_on: false,
            wants: crate::model::Wanted::Service {
                service: host.clone(),
            },
        });
    }
}

/// The digest the project as written gives each service it declares.
pub(super) fn digests(ctx: &Ctx) -> BTreeMap<String, String> {
    let wanted = read(ctx).into_iter();
    wanted.map(|(service, one)| (service, one.digest)).collect()
}

/// What is said of `guard`, created again to join a network.
fn rebuilding(guard: &str) -> String {
    format!(
        "{guard} joins another network, which its firewall lets in only from its start on, so \
         {guard} and what runs in its network are started again"
    )
}

/// Every container of the project that is up, or on its way there.
async fn up(ctx: &Ctx) -> Vec<Container> {
    ctx.seams
        .engine
        .list(&ctx.settings.project)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(running)
        .collect()
}

/// What a start of `scope`, or of everything, creates again, every other container of the
/// project brought onto its service's networks.
async fn converged(ctx: &Ctx, scope: &[String], displaced: &[String]) -> Converged {
    let Some((text, wanted, unlabelled)) = written(ctx) else {
        return Converged::default();
    };
    if let Some(why) = unlabelled {
        ctx.narrator
            .say(&format!(
                "the labels of the project could not be written: {why}"
            ))
            .await;
    }
    let reached = reached(&wanted, scope);
    let owned = crate::project::document::networks_named(&text, &ctx.settings.project);
    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .unwrap_or_default();
    let starting_more = ctx.installs_more();
    let networks = ctx
        .seams
        .networks
        .networks(&ctx.settings.project)
        .await
        .ok();
    let mut renewed = BTreeSet::new();
    let mut unreached = BTreeSet::new();
    let mut rebuilt = Vec::new();
    for container in &containers {
        let Some(one) = wanted.get(&container.service) else {
            continue;
        };
        let within = reached.contains(container.service.as_str());
        if !within && one.networks.is_empty() && !container.networks.is_empty() {
            continue;
        }
        let missing = missing(container, one);
        if one.walled && missing && starting_more {
            continue;
        }
        let cut_off = one.walled && (missing || displaced.contains(&container.service));
        let unhanded = one.handed && unhanded(container, one, displaced);
        if cut_off && running(container) {
            rebuilt.push(container.service.clone());
        }
        if !within && running(container) && (unhanded || cut_off) {
            unreached.insert(container.service.clone());
            continue;
        }
        let stale = container.entry.as_deref() != Some(one.digest.as_str())
            || displaced.contains(&container.service)
            || cut_off
            || (within && moved(ctx, container, one).await)
            || (within && severed::unhoused(container, &containers))
            || (within && severed::severed(ctx, container, networks.as_deref()).await);
        let kept = !(within && stale) && joined(ctx, container, one, &owned).await;
        if within && !kept {
            renewed.insert(container.service.clone());
        }
    }
    let up: Vec<Container> = containers
        .iter()
        .filter(|container| running(container))
        .cloned()
        .collect();
    let gone = with_insiders(&wanted, &containers, renewed);
    Converged {
        unreached: with_insiders(&wanted, &up, unreached)
            .into_iter()
            .filter(|service| !gone.contains(service))
            .collect(),
        gone: gone.into_iter().collect(),
        rebuilt,
    }
}

/// Whether `service` runs in a container lemonfiber labelled as created from another entry
/// than the one the project as written gives it.
pub(crate) async fn outdated(ctx: &Ctx, service: &str) -> bool {
    let Some((_, mut wanted, _)) = written(ctx) else {
        return false;
    };
    let Some(digest) = wanted.remove(service).map(|one| one.digest) else {
        return false;
    };
    ctx.seams
        .engine
        .list(&ctx.settings.project)
        .await
        .unwrap_or_default()
        .iter()
        .filter(|container| container.service == service && running(container))
        .any(|container| container.entry.as_ref().is_some_and(|held| *held != digest))
}

/// Whether `container` is up, or on its way there.
pub(super) fn running(container: &Container) -> bool {
    matches!(
        container.lifecycle,
        Lifecycle::Running | Lifecycle::Restarting
    )
}

/// Whether the fence `one` wants joins a network `container` is not on and was created
/// handed something else, or one of its networks was created again under it.
fn unhanded(container: &Container, one: &Wanted, displaced: &[String]) -> bool {
    displaced.contains(&container.service)
        || (container.entry.as_deref() != Some(one.digest.as_str()) && missing(container, one))
}

/// Whether `one` wants a network `container` is not on.
fn missing(container: &Container, one: &Wanted) -> bool {
    one.networks
        .iter()
        .any(|(network, ..)| !container.networks.contains(network))
}

/// What the project as written beneath the project directory wants of each service it
/// declares; nothing where no project is written.
fn read(ctx: &Ctx) -> BTreeMap<String, Wanted> {
    super::directory(ctx)
        .and_then(|directory| {
            let text = std::fs::read_to_string(directory.join(crate::project::FILE)).ok()?;
            Some(wanted(
                &text,
                &overlays(ctx),
                &directory,
                &ctx.settings.project,
            ))
        })
        .unwrap_or_default()
}

/// `renewed`, and every service with a container in `containers` running inside the network
/// of one of them, through every service each runs inside: a container whose namespace is
/// created again is left on the one that went.
fn with_insiders(
    wanted: &BTreeMap<String, Wanted>,
    containers: &[Container],
    mut renewed: BTreeSet<String>,
) -> BTreeSet<String> {
    loop {
        let more: Vec<String> = containers
            .iter()
            .filter(|container| !renewed.contains(&container.service))
            .filter(|container| {
                wanted
                    .get(&container.service)
                    .and_then(|one| one.inside.as_ref())
                    .is_some_and(|host| renewed.contains(host))
            })
            .map(|container| container.service.clone())
            .collect();
        if more.is_empty() {
            return renewed;
        }
        renewed.extend(more);
    }
}

/// The project as written beneath the project directory, what each service it declares
/// wants, and why its labels could not be written, where they could not; nothing where no
/// project is written.
fn written(ctx: &Ctx) -> Option<(String, BTreeMap<String, Wanted>, Option<String>)> {
    let directory = super::directory(ctx)?;
    let text = std::fs::read_to_string(directory.join(crate::project::FILE)).ok()?;
    let (wanted, unlabelled) = match wanted_labelled(ctx, &directory, &text) {
        Ok(wanted) => (wanted, None),
        Err((wanted, why)) => (wanted, Some(why)),
    };
    Some((text, wanted, unlabelled))
}

/// Whether the image `one` names is on this machine another than the one `container` runs.
async fn moved(ctx: &Ctx, container: &Container, one: &Wanted) -> bool {
    let Some(reference) = one.image.as_deref() else {
        return false;
    };
    matches!(
        ctx.seams.images.identified(reference).await,
        Ok(Some(id)) if id != container.image_id
    )
}

/// Connect `container` to each network `one` joins, again where the names it answers to there
/// or its address there changed, and disconnect it from each of `owned` it no longer joins;
/// whether the engine did each.
async fn joined(ctx: &Ctx, container: &Container, one: &Wanted, owned: &BTreeSet<String>) -> bool {
    let on: Vec<&crate::project::document::Joined> = one
        .networks
        .iter()
        .filter(|(network, ..)| container.networks.contains(network))
        .collect();
    let standing = if on.is_empty() {
        Vec::new()
    } else {
        let Ok(footing) = ctx.seams.networks.footing(&container.id).await else {
            return false;
        };
        footing.endpoints
    };
    let mut done = true;
    for (network, aliases, address) in &one.networks {
        if on.iter().any(|(joined, ..)| joined == network) {
            if standing
                .iter()
                .find(|endpoint| endpoint.network == *network)
                .is_none_or(|endpoint| holds(endpoint, aliases, address.as_deref()))
            {
                continue;
            }
            done &= ctx
                .seams
                .networks
                .disconnected(network, &container.id)
                .await
                .is_ok();
        }
        let joining = Joining {
            network,
            container: &container.id,
            aliases,
            address: address.as_deref(),
        };
        done &= ctx.seams.networks.connected(joining).await.is_ok();
    }
    for network in container.networks.iter().filter(|network| {
        owned.contains(*network) && !one.networks.iter().any(|(name, ..)| name == *network)
    }) {
        done &= ctx
            .seams
            .networks
            .disconnected(network, &container.id)
            .await
            .is_ok();
    }
    done
}

/// Whether `endpoint` answers to exactly `aliases` and holds `address`.
fn holds(endpoint: &Endpoint, aliases: &[String], address: Option<&str>) -> bool {
    let held: BTreeSet<&str> = endpoint.aliases.iter().map(String::as_str).collect();
    let wanted: BTreeSet<&str> = aliases.iter().map(String::as_str).collect();
    endpoint.address.as_deref() == address && held == wanted
}

/// Write the labels file beneath `directory` for `document` and the operator's overlays.
///
/// # Errors
///
/// Where the file cannot be written.
pub(super) fn labelled(ctx: &Ctx, directory: &Path, document: &str) -> Result<(), String> {
    wanted_labelled(ctx, directory, document)
        .map(|_| ())
        .map_err(|(_, why)| why)
}

/// Each file the operator layers over the project that can be read, in their order.
pub(crate) fn overlays(ctx: &Ctx) -> Vec<String> {
    ctx.settings
        .overlays
        .iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .collect()
}

/// What each service `document` and the operator's overlays declare wants, its digest
/// written to the labels file beneath `directory`, or with why that file could not be
/// written.
fn wanted_labelled(
    ctx: &Ctx,
    directory: &Path,
    document: &str,
) -> Result<BTreeMap<String, Wanted>, (BTreeMap<String, Wanted>, String)> {
    let wanted = wanted(document, &overlays(ctx), directory, &ctx.settings.project);
    match super::fencing::kept(&directory.join(crate::project::LABELS), &labels(&wanted)) {
        Ok(()) => Ok(wanted),
        Err(why) => Err((wanted, why)),
    }
}

/// What `document` and `overlays` want of each service they declare, its secrets files read
/// beneath `directory`, the networks named as the engine names them for `project`.
fn wanted(
    document: &str,
    overlays: &[String],
    directory: &Path,
    project: &str,
) -> BTreeMap<String, Wanted> {
    let written = crate::project::document::written(document, overlays, project);
    let own: BTreeMap<&str, String> = written
        .iter()
        .map(|(service, one)| {
            let files: String = one
                .secrets_files
                .iter()
                .map(|file| std::fs::read_to_string(directory.join(file)).unwrap_or_default())
                .collect();
            (service.as_str(), one.entries.concat() + &files)
        })
        .collect();
    let hosts: BTreeSet<&str> = written
        .values()
        .filter_map(|one| one.inside.as_deref())
        .collect();
    let holding = |one: &crate::project::document::Written, said: &str| {
        one.entries.iter().any(|entry| entry.contains(said))
    };
    written
        .iter()
        .map(|(service, one)| {
            let fence =
                holding(one, crate::fence::HOST_ADDRESSES) || holding(one, crate::fence::NETWORKS);
            let wanted = Wanted {
                digest: sha256(&folded(service, &written, &own)),
                networks: one.networks.clone(),
                depends: one.depends.clone(),
                image: one.image.clone(),
                inside: one.inside.clone(),
                handed: holding(one, crate::fence::NETWORKS),
                walled: !fence
                    && hosts.contains(service.as_str())
                    && crate::fence::GRANTED
                        .iter()
                        .any(|granted| holding(one, granted)),
            };
            (service.clone(), wanted)
        })
        .collect()
}

/// What `service`'s digest is taken over: its own, `own` says, then that of each service it
/// runs inside the network of in turn, so a service is created again with the one whose
/// network it runs inside.
fn folded(
    service: &str,
    written: &BTreeMap<String, crate::project::document::Written>,
    own: &BTreeMap<&str, String>,
) -> String {
    let mut seen = BTreeSet::new();
    let mut folded = String::new();
    let mut at = Some(service);
    while let Some(one) = at.filter(|one| seen.insert(*one)) {
        folded.push_str(own.get(one).map_or("", String::as_str));
        at = written
            .get(one)
            .and_then(|written| written.inside.as_deref());
    }
    folded
}

/// Each service a start of `scope` reaches, through every service each waits for, or every
/// service where `scope` is empty.
fn reached<'a>(wanted: &'a BTreeMap<String, Wanted>, scope: &'a [String]) -> BTreeSet<&'a str> {
    if scope.is_empty() {
        return wanted.keys().map(String::as_str).collect();
    }
    let mut reached = BTreeSet::new();
    let mut pending: Vec<&str> = scope.iter().map(String::as_str).collect();
    while let Some(service) = pending.pop() {
        if !reached.insert(service) {
            continue;
        }
        if let Some(one) = wanted.get(service) {
            pending.extend(one.depends.iter().map(String::as_str));
        }
    }
    reached
}

/// The labels file: each service labelled with its digest.
fn labels(wanted: &BTreeMap<String, Wanted>) -> String {
    let services: BTreeMap<&str, BTreeMap<&str, BTreeMap<&str, &str>>> = wanted
        .iter()
        .map(|(service, one)| {
            let labels = BTreeMap::from([(ENTRY_LABEL, one.digest.as_str())]);
            (service.as_str(), BTreeMap::from([("labels", labels)]))
        })
        .collect();
    crate::project::document::yaml(&BTreeMap::from([("services", services)]))
}

#[cfg(test)]
mod tests;
