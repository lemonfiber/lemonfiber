//! The containers a start creates again, and every other container of the project brought
//! onto the networks its service joins where it runs.
//!
//! The program running the project creates a container again whenever its service's
//! networks change, so a start tells it to create only what is missing and decides itself
//! what goes first. Each service's digest is read from the project as written: its entry
//! apart from what orders and selects services and the networks it joins, each overlay's
//! entry for it the same, and every secrets file it names. Each is written into the
//! project's labels file, so a container created now is labelled with it. A container the
//! start reaches goes where its label differs, the image its service names is another one
//! here than the one it runs, or it was on a network created again, so the start creates it
//! again. Every other container is connected to each network its service joins and
//! disconnected from each network of the project it no longer joins, and one the engine
//! would not connect or disconnect goes as well where the start reaches it. One keeping a
//! firewall for what runs inside its network may let in only the networks it was on when it
//! started, so it joins another by being created again, with everything inside it: once for
//! a start that installs several parts, after the last of them. A container on
//! networks of its own whose service now joins none, run inside another's network or held
//! back, is left on them until a start reaches it. A service's
//! digest takes in that of each service it runs inside the network of, and a container
//! running inside the network of one that goes goes too, so none is left on a namespace that
//! went. Where a container cannot be taken away, the start is refused.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use lemonfiber_ports::docker::{Container, Endpoint, Joining, Lifecycle, ENTRY_LABEL};

use super::super::Ctx;
use crate::error::codes::stack::CONTAINER_NOT_RENEWED;
use crate::error::{Problem, Remedy};
use crate::ports::digest::sha256;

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
/// Where the containers to be created again could not be taken away, or those of such a fence
/// could not be created again.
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
    for guard in &rebuilt {
        ctx.narrator.say(&rebuilding(guard)).await;
    }
    if !gone.is_empty() {
        obeyed(ctx, &removing(gone.clone()))
            .await
            .map_err(|why| unrenewed(&gone, &why))?;
    }
    if unreached.is_empty() {
        return Ok(());
    }
    for command in super::handing::commands(ctx, &unreached) {
        obeyed(ctx, &command)
            .await
            .map_err(|why| unrenewed(&unreached, &why))?;
    }
    Ok(())
}

/// What is said of `guard`, created again to join a network.
fn rebuilding(guard: &str) -> String {
    format!(
        "{guard} joins another network, which its firewall lets in only from its start on, so \
         {guard} and what runs in its network are started again"
    )
}

/// What an act on a plugin does with the services of the project.
#[derive(Debug, Default)]
pub(crate) struct Act {
    /// The plugin's own services, with what is written beside them.
    pub(crate) own: Vec<String>,
    /// Those of them it starts.
    pub(crate) starting: Vec<String>,
    /// Those of the version it replaces, which it takes away.
    pub(crate) stopping: Vec<String>,
    /// The proxy, which it brings up to date with the ports the project publishes on it.
    pub(crate) proxy: Option<String>,
    /// Each service of the stack's own it moves onto its plugin, or brings to another copy.
    pub(crate) moving: Vec<String>,
    /// Each network it takes away and creates again, by the engine's name for it.
    pub(crate) recreated: Vec<String>,
}

/// Each running service that is not one of the plugin's own and that `act` stops and starts
/// again once `document` is the project: what its start reaches and creates again, each it moves
/// onto its plugin, the proxy where its entry changed, each guard and each fence that joins a
/// network it is not on or whose network is created again, and everything running inside the
/// network of one that goes.
pub(crate) async fn restarted_by(ctx: &Ctx, document: &str, act: &Act) -> Vec<String> {
    let Some(directory) = super::directory(ctx) else {
        return Vec::new();
    };
    let wanted = wanted(document, &overlays(ctx), &directory, &ctx.settings.project);
    let up = up(ctx).await;
    let starting: Vec<String> = with_insiders(&wanted, &up, act.starting.iter().cloned().collect())
        .into_iter()
        .collect();
    let reached = if starting.is_empty() {
        BTreeSet::new()
    } else {
        reached(&wanted, &starting)
    };
    let mut again = BTreeSet::new();
    for container in &up {
        let service = &container.service;
        let Some(one) = wanted.get(service) else {
            continue;
        };
        let within = reached.contains(service.as_str());
        let fronting = act.proxy.as_ref() == Some(service)
            && container
                .entry
                .as_ref()
                .is_some_and(|held| *held != one.digest);
        let displaced = container
            .networks
            .iter()
            .any(|network| act.recreated.contains(network));
        if act.stopping.contains(service)
            || act.moving.contains(service)
            || fronting
            || rejoins(container, one, displaced)
            || (within
                && (displaced
                    || container.entry.as_deref() != Some(one.digest.as_str())
                    || moved(ctx, container, one).await))
        {
            again.insert(service.clone());
        }
    }
    with_insiders(&wanted, &up, again)
        .into_iter()
        .filter(|service| !act.own.contains(service) && !act.stopping.contains(service))
        .collect()
}

/// Whether `container` is created again to join a network `one` wants, or one created again
/// where it is `displaced`: a guard, or a fence created handed something else.
fn rejoins(container: &Container, one: &Wanted, displaced: bool) -> bool {
    (one.walled && (displaced || missing(container, one)))
        || (one.handed && (displaced || unhanded(container, one, &[])))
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

/// Run `command`, answering why not where it did not succeed.
pub(super) async fn obeyed(ctx: &Ctx, command: &[String]) -> Result<(), String> {
    match ctx.seams.runner.run(command).await {
        Ok(output) if output.succeeded() => Ok(()),
        Ok(refused) => Err(refused.stderr.trim().to_owned()),
        Err(why) => Err(why.to_string()),
    }
}

/// The refusal of a start whose containers `gone` could not be taken away first.
fn unrenewed(gone: &[String], why: &str) -> Box<Problem> {
    Box::new(
        Problem::new(
            CONTAINER_NOT_RENEWED,
            format!(
                "The containers of {} could not be taken away and created again, so nothing \
                 was started",
                gone.join(", ")
            ),
            "lemonfiber creates these containers again from the project as written, and one \
             started now would run as it was created, outside its fence or on an image the \
             project no longer names.",
            Remedy::new("Check the container engine is running, then start again"),
        )
        .with_detail(why.to_owned()),
    )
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
            || (within && moved(ctx, container, one).await);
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

/// Each of `services` running now, and every service running inside the network of one of
/// them: what stops where they stop, and starts where they start again.
pub(crate) async fn running_with_insiders(ctx: &Ctx, services: &[String]) -> Vec<String> {
    let up = up(ctx).await;
    let named = up
        .iter()
        .map(|container| container.service.clone())
        .filter(|service| services.contains(service))
        .collect();
    with_insiders(&read(ctx), &up, named).into_iter().collect()
}

/// `services`, and every other service running now inside the network of one of them, whether
/// or not that one runs itself.
pub(crate) async fn with_running_insiders(ctx: &Ctx, services: &[String]) -> Vec<String> {
    let wanted = read(ctx);
    let hosts = wanted.values().filter_map(|one| one.inside.as_ref());
    if !hosts.into_iter().any(|host| services.contains(host)) {
        return services.to_vec();
    }
    let up = up(ctx).await;
    let named = services.iter().cloned().collect();
    let mut all = services.to_vec();
    all.extend(
        with_insiders(&wanted, &up, named)
            .into_iter()
            .filter(|service| !services.contains(service)),
    );
    all
}

/// One service the project as written runs inside another's network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Placing {
    /// The service.
    pub(super) service: String,
    /// The service it is written inside.
    pub(super) host: String,
    /// The service at the end of each it is inside in turn, which holds the network.
    pub(super) root: String,
}

/// Each service the project as written runs inside another's network.
pub(super) fn placed_inside(ctx: &Ctx) -> Vec<Placing> {
    let wanted = read(ctx);
    wanted
        .iter()
        .filter_map(|(service, one)| {
            let host = one.inside.clone()?;
            let mut seen = BTreeSet::from([service.clone()]);
            let mut root = host.clone();
            while let Some(next) = wanted.get(&root).and_then(|one| one.inside.clone()) {
                if !seen.insert(root.clone()) {
                    return None;
                }
                root = next;
            }
            Some(Placing {
                service: service.clone(),
                host,
                root,
            })
        })
        .collect()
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
        let Ok(standing) = ctx.seams.networks.endpoints(&container.id).await else {
            return false;
        };
        standing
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
