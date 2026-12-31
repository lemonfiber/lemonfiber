//! The services left behind in a network that is gone: each that runs inside another's, whose
//! container was started or created again since, so it has no network at all until it is
//! started again itself.
//!
//! Each is told from the network: from whose network the engine says it is in, and from the
//! addresses the fence's image reads in the network of each of the two, in a throwaway
//! container joined to it. A network that is gone no longer holds the address the other's
//! container has.

use std::collections::BTreeSet;
use std::net::IpAddr;
use std::time::Duration;

use futures_util::future::BoxFuture;
use lemonfiber_ports::docker::{Container, Health};

use super::converging::{fetched, placed_inside, running, unasked, Placing};
use super::handing;
use crate::app::engine::grounded;
use crate::app::Ctx;
use crate::fence::asking::{within, Engine};

/// How often the service whose network one belongs in is asked whether it is ready.
const POLL: Duration = Duration::from_millis(500);

/// How often two networks are read before one is said to be gone, since a service may take
/// an address between the reading of the one and of the other.
const READINGS: usize = 2;

/// One service left behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Behind {
    /// The service.
    pub(crate) service: String,
    /// The service whose network it runs in.
    pub(crate) host: String,
}

/// What reading the networks came to.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Networks {
    /// Each service left behind.
    pub(crate) behind: Vec<Behind>,
    /// Each service whose network could not be read, and why.
    pub(crate) unread: Vec<(String, String)>,
    /// How many services run inside another's network.
    pub(crate) inside: usize,
}

/// Which services running inside another's network were left behind, of those `asked` names
/// or everything where it names none; the fence's image is fetched first where `engine` says.
///
/// # Errors
///
/// Why the engine did not say what it holds.
pub(crate) async fn read(
    ctx: &Ctx,
    engine: Engine<'_>,
    image: Option<&str>,
    asked: &[String],
) -> Result<Networks, String> {
    let placed: Vec<Placing> = placed_inside(ctx)
        .into_iter()
        .filter(|one| asked.is_empty() || asked.contains(&one.service) || asked.contains(&one.root))
        .collect();
    if placed.is_empty() {
        return Ok(Networks::default());
    }
    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_err(|why| why.to_string())?;
    let up = |service: &str| {
        containers
            .iter()
            .find(|one| one.service == service && running(one))
    };
    let judged = placed.iter().filter_map(|one| {
        let (service, root) = (up(&one.service)?, up(&one.root)?);
        let host = up(&one.host);
        service.inside.is_some().then_some(async move {
            let lost = lost((engine, image), service, host, root).await;
            (one, lost)
        })
    });
    let mut networks = Networks::default();
    for (one, lost) in futures_util::future::join_all(judged).await {
        networks.inside += 1;
        match lost {
            Ok(false) => {}
            Ok(true) => networks.behind.push(Behind {
                service: one.service.clone(),
                host: one.root.clone(),
            }),
            Err(why) => networks.unread.push((one.service.clone(), why)),
        }
    }
    Ok(networks)
}

/// Whether `service` is in a network that is gone: the engine puts it in another container's
/// than the one `host` has now, or its network lacks an address `root`'s holds.
async fn lost(
    (engine, image): (Engine<'_>, Option<&str>),
    service: &Container,
    host: Option<&Container>,
    root: &Container,
) -> Result<bool, String> {
    if host.map(|host| &host.id) != service.inside.as_ref() {
        return Ok(true);
    }
    let image = image.ok_or("this build pins no fence image")?;
    for _ in 0..READINGS {
        let held: BTreeSet<IpAddr> = within(engine, image, &root.id).await?;
        let seen: BTreeSet<IpAddr> = within(engine, image, &service.id).await?;
        if held.is_subset(&seen) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Start again each service left behind in the network of one of `addressed`, or among them,
/// once the service whose network it belongs in is ready, saying each; one whose host does
/// not get ready is left as it is and named. Whether it started any again.
pub(crate) fn rejoined<'a>(ctx: &'a Ctx, addressed: &'a [String]) -> BoxFuture<'a, bool> {
    Box::pin(healed(ctx, addressed))
}

/// `ctx` held to `whole` from the moment the last of what a start of `addressed` starts was
/// started, once each service left behind is started again as [`rejoined`] does: one that had to
/// wait for the service whose network it runs in has as long to come up as any other.
pub(crate) async fn bounded(ctx: &Ctx, addressed: &[String], whole: Duration) -> Box<Ctx> {
    let bounded = ctx.bounded(whole);
    if rejoined(&bounded, addressed).await {
        ctx.bounded(whole)
    } else {
        bounded
    }
}

/// What [`rejoined`] does.
async fn healed(ctx: &Ctx, addressed: &[String]) -> bool {
    let read = read(
        ctx,
        super::fencing::engine(ctx),
        lemonfiber_bundled::FENCE,
        addressed,
    )
    .await
    .unwrap_or_default();
    if read.behind.is_empty() {
        return false;
    }
    let hosts: BTreeSet<&str> = read.behind.iter().map(|one| one.host.as_str()).collect();
    let unready = unready(ctx, hosts).await;
    let mut again = Vec::new();
    for Behind { service, host } in &read.behind {
        if let Err(away) = grounded::over(ctx, std::slice::from_ref(service)).await {
            let left = format!(
                "{service} has no network: {host}, whose network it runs in, was started again. \
                 {service} is left as it is, and lemonfiber up starts it again once this is put \
                 right: {}",
                away.summary
            );
            ctx.narrator.say(&left).await;
            continue;
        }
        if unready.contains(host) {
            let left = format!(
                "{service} has no network: {host}, whose network it runs in, was started again \
                 and is not ready. {service} is left as it is, and lemonfiber up starts it again \
                 once {host} is ready"
            );
            ctx.narrator.say(&left).await;
            continue;
        }
        again.push(service.clone());
        let lost = format!(
            "{host} was started again under {service}, which runs in its network and lost it"
        );
        ctx.narrator.say(&unasked(service, &lost)).await;
    }
    if again.is_empty() {
        return false;
    }
    let came_to = match fetched(ctx, &again, &[]).await {
        Ok(()) => handing::recreated(ctx, &again).await,
        refused => refused,
    };
    let Err(problem) = came_to else {
        return true;
    };
    ctx.narrator
        .say(&format!(
            "{} could not be started again: {}",
            again.join(", "),
            problem.detail.unwrap_or(problem.summary)
        ))
        .await;
    false
}

/// Each of `hosts` that does not get ready within the bound `ctx` is held to.
async fn unready(ctx: &Ctx, hosts: BTreeSet<&str>) -> BTreeSet<String> {
    let deadline = ctx.deadline();
    loop {
        let containers = ctx
            .seams
            .engine
            .list(&ctx.settings.project)
            .await
            .unwrap_or_default();
        let waiting: BTreeSet<String> = hosts
            .iter()
            .filter(|host| {
                !containers
                    .iter()
                    .any(|one| one.service == **host && ready(one))
            })
            .map(|host| (*host).to_owned())
            .collect();
        if waiting.is_empty() || ctx.seams.clock.now() >= deadline {
            return waiting;
        }
        tokio::time::sleep(POLL).await;
    }
}

/// Whether `container` runs and its own probe, where it has one, passes.
fn ready(container: &Container) -> bool {
    running(container) && matches!(container.health, Health::Healthy | Health::None)
}

#[cfg(test)]
mod tests;
