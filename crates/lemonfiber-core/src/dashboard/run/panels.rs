//! Reading each panel of the dashboard from the source behind it.
//!
//! Apart from the gather that paces them, because what a panel reads and how often it
//! is read change for different reasons: these move when a source answers in a new
//! shape, and the gather moves when the screen's rhythm does.

use std::collections::BTreeSet;
use std::path::Path;

use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::app::at_work::Working;
use crate::condition::Conditions;
use crate::dashboard::{Hardlink, Panel, Queue, Reading, Snapshot, Storage, Transfer, Vpn, eta};
use crate::docker::{Service, survey_beside};
use crate::doctor::vpn::{Grant, Told, Up, VpnReading, read_vpn};
use crate::error::Diagnose;
use crate::health::observed::check_of;
use crate::health::{Egress, Reach, Summary, observed};
use crate::model::FrontDoorReport;
use crate::ports::service::QueueDepth;
use crate::queue::run::Answered;
use crate::storage::{Linked, test_link};

use crate::app::targets::{curator_targets, download_targets, host_fillers, read_transfers};

/// What the engine said of the stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Engine {
    /// Every service the stack declares, and every plugin's.
    pub(super) services: Vec<Service>,
    /// The containers running under the project that nothing declares.
    pub(super) undeclared: Vec<crate::docker::Undeclared>,
    /// The id of each service a command of lemonfiber's own was bringing up or down.
    pub(super) on_their_way: BTreeSet<String>,
}

/// What the household has asked for, for the panel beside the door.
///
/// The same reading `household` answers with, so the screen and the question cannot
/// report different requests. A failure is carried as an unavailable panel rather
/// than emptying the screen: a request service that is down is a thing to say, not a
/// household that has asked for nothing.
pub(super) async fn waiting_on(ctx: &Ctx) -> Panel<crate::model::HouseholdReport> {
    match Box::pin(crate::household::run::household(ctx, None)).await {
        Ok(report) => Panel::Ready(report),
        Err(problem) => Panel::unavailable(problem.summary.clone()),
    }
}

/// The one address to hand somebody who lives here, from the reading the panels
/// beside it are built from.
///
/// Assembled here rather than left to whichever surface draws it, so the screen and
/// `lemonfiber front-door` cannot come to name different doors. What the machine
/// calls itself is asked at the door's own pace and handed in, so a machine renamed
/// since is named as it is now within a minute.
///
/// A panel rather than a value, because it has the same two sources every other
/// panel has: a stack that will not read and an engine that will not answer both
/// leave it unfillable, and each says which in its own words.
pub(super) fn front_door(
    ctx: &Ctx,
    manifest: Result<&Manifest, &String>,
    services: &Panel<Vec<Service>>,
    undeclared: &[crate::docker::Undeclared],
    named: Option<&str>,
) -> Panel<FrontDoorReport> {
    let manifest = match manifest {
        Ok(manifest) => manifest,
        Err(reason) => return Panel::unavailable(reason.clone()),
    };
    let running = match services {
        Panel::Ready(running) => running,
        Panel::Unavailable { reason } => return Panel::unavailable(reason.clone()),
        Panel::Pending => return Panel::Pending,
    };
    // A record of what is installed that will not read leaves the stack's own services
    // to answer for the door, as the command that shows it does.
    let register = crate::app::plugins::read_or_empty(ctx);
    let fillers = crate::wiring::Fillers::of(
        manifest,
        register.installed(),
        &crate::app::targets::chosen_fillers(ctx),
        None,
    )
    .numbered(crate::app::targets::ordinals(ctx));
    Panel::Ready(crate::door::run::assembled(
        &crate::door::candidates(&manifest.services, register.installed(), &fillers),
        crate::door::run::Running {
            surveyed: running,
            undeclared,
        },
        &crate::door::run::place(ctx, named),
        ctx.settings.front_door.as_deref(),
        crate::door::Whence::Home,
    ))
}

/// What the download clients are moving, in the shape the queue check reads:
/// what it is called, how far along, and whether it is going anywhere.
///
/// A speed nobody could read counts as moving: not knowing is not evidence of a
/// stall, and calling it one would raise a fault about a reading rather than
/// about a download.
pub(super) fn downloading(transfers: &Panel<Vec<Transfer>>) -> Vec<(String, u8, bool)> {
    match transfers {
        Panel::Ready(transfers) => transfers
            .iter()
            .map(|transfer| {
                let moving = transfer.speed.value().is_none_or(|speed| *speed > 0);
                (transfer.name.clone(), transfer.progress, moving)
            })
            .collect(),
        Panel::Unavailable { .. } | Panel::Pending => Vec::new(),
    }
}

/// Record what this refresh saw against the store the last one left, and
/// summarise from it.
///
/// Through the store rather than straight from the observations, because how long
/// a fault has lasted is the difference between a service that restarted once and
/// one that has been down all morning — and the summary grades them differently.
/// Read and written each refresh: the file is small, and a refresh that is not
/// remembered is one the next one has to guess about.
///
/// Each service of `on_their_way` neither raises nor clears anything: how it stands is
/// read once the command bringing it up or down is done.
pub(super) fn summarise(
    ctx: &Ctx,
    reach: Reach,
    services: &[Service],
    egress: Egress,
    on_their_way: &BTreeSet<String>,
    conditions: &mut Conditions,
) -> Summary {
    let now = ctx.stamp();
    let unproven: Vec<String> = services
        .iter()
        .filter(|service| on_their_way.contains(&service.id))
        .map(check_of)
        .collect();
    let looked = observed(services, egress);
    for (check, fault) in looked
        .into_iter()
        .filter(|(check, _)| !unproven.contains(check))
    {
        conditions.observe(&check, fault.as_ref(), now);
    }
    // Everything the store knows, not only what is raised: a fault that has been
    // flapping is not called fixed the moment it blinks off.
    let summary = Summary::of(reach, &conditions.all(), now);
    if egress == Egress::Awaited {
        return summary.unsettled();
    }
    summary
}

/// What one download's speed was last time it was seen, where it was.
///
/// Matched by name, since that is what identifies the same download across
/// refreshes; a download that has only just appeared has nothing to carry.
pub(super) fn last_speed<'a>(
    previous: Option<&'a Snapshot>,
    name: &str,
) -> Option<&'a Reading<u64>> {
    match previous.map(|snapshot| &snapshot.transfers) {
        Some(Panel::Ready(active)) => active
            .iter()
            .find(|transfer| transfer.name == name)
            .map(|transfer| &transfer.speed),
        _ => None,
    }
}

/// What the configuration volume's free space last read as, where it read at all.
pub(super) fn last_config_free(previous: Option<&Snapshot>) -> Option<&Reading<u64>> {
    match previous.map(|was| &was.storage) {
        Some(Panel::Ready(storage)) => Some(&storage.config_free),
        _ => None,
    }
}

/// What the volume's free space last read as, where it read at all.
pub(super) fn last_free(previous: Option<&Snapshot>) -> Option<&Reading<u64>> {
    match previous.map(|snapshot| &snapshot.storage) {
        Some(Panel::Ready(storage)) => Some(&storage.free),
        _ => None,
    }
}

/// What the VPN panel proved about the download client's traffic.
///
/// A panel that could not be filled is unreadable rather than fine: the reason to
/// run a torrent client behind a tunnel is unverified, and the summary is entitled
/// to say so.
pub(super) fn egress(vpn: Option<&Panel<Vpn>>) -> Egress {
    match vpn {
        None => Egress::NotApplicable,
        Some(Panel::Unavailable { .. }) => Egress::Unreadable,
        Some(Panel::Pending) => Egress::Awaited,
        Some(Panel::Ready(vpn)) if vpn.egress_matches => Egress::Behind,
        Some(Panel::Ready(_)) => Egress::Leaking,
    }
}

/// The combined rate the active downloads are landing on the disk at — the sum of
/// the speeds actually reported this refresh, in bytes per second. A source that
/// went quiet contributes nothing rather than a guess, so a stalled queue projects
/// no exhaustion rather than a false one.
pub(super) fn download_rate(transfers: &Panel<Vec<Transfer>>) -> u64 {
    match transfers {
        Panel::Ready(active) => active
            .iter()
            .filter_map(|transfer| match transfer.speed {
                Reading::Known(bytes) => Some(bytes),
                Reading::Stale(_) | Reading::Unknown => None,
            })
            .sum(),
        Panel::Unavailable { .. } | Panel::Pending => 0,
    }
}

/// The active downloads across the stack's download clients.
///
/// Resolves the download clients to host-side targets, then reads each on its own shape —
/// the torrent client authenticated with the recorded password, the Usenet client with the
/// key it wrote to disk. A client not yet seeded (no password, or no key on disk) or one
/// that will not answer is left out rather than failing the panel; only a stack that cannot
/// be read at all leaves the whole panel unavailable, since then there is nothing to ask.
/// The protocol is set from which client answered, not trusted from the answer.
pub(super) async fn transfers(
    ctx: &Ctx,
    manifest: Result<&Manifest, &String>,
    project: Option<&Path>,
    previous: Option<&Snapshot>,
) -> Panel<Vec<Transfer>> {
    let manifest = match manifest {
        Ok(manifest) => manifest,
        Err(reason) => return Panel::unavailable(reason.clone()),
    };
    let targets = download_targets(ctx, &host_fillers(ctx, manifest, project)).await;

    // Read at once rather than in series, for the reason `doctor` runs its checks
    // that way: these are independent HTTP calls to different services, so a refresh
    // costs the slowest client rather than the sum of them — and this one happens
    // every second, where a diagnosis happens when it is asked for. `join_all` keeps
    // the order, so the panel reads the same as when they were read one at a time.
    let read = futures_util::future::join_all(
        targets
            .iter()
            .map(|target| async move { (target.protocol, read_transfers(target).await) }),
    )
    .await;

    let mut active = Vec::new();
    for (protocol, downloads) in read {
        active.extend(downloads.into_iter().map(|download| {
            Transfer {
                name: download.name.clone(),
                protocol,
                progress: download.progress,
                // A speed the client reported this refresh is known even at zero (a
                // stall); one it did not report falls back to what the same download
                // last reported, marked stale, and is unknown only where there is no
                // such thing to fall back to.
                speed: download
                    .speed
                    .map_or(Reading::Unknown, Reading::Known)
                    .or_stale(last_speed(previous, &download.name)),
                eta: download.eta,
            }
        }));
    }
    Panel::Ready(active)
}

/// What the VPN is doing, and whether the download client is genuinely behind it.
///
/// `None` where the stack has no VPN-contained torrent client — the panel does not
/// apply, rather than showing an empty box. Otherwise the tunnel's exit address,
/// country and forwarded port, and the egress-match that proves the client's
/// traffic leaves through it, or the reason none of that could be read. Reuses the
/// leak check's own containers and exec-reads ([`read_vpn`]) so the panel and the
/// diagnostic cannot disagree about what the tunnel is doing, and asks the egress guard
/// whether its tunnel is up before anything else, as the check does.
pub(super) async fn vpn(
    ctx: &Ctx,
    manifest: Result<&Manifest, &String>,
    project: Option<&Path>,
) -> Option<Panel<Vpn>> {
    let manifest = match manifest {
        Ok(manifest) => manifest,
        Err(reason) => return Some(Panel::unavailable(reason.clone())),
    };
    let supported = ctx.settings.supported();
    let up = if supported.tunnelled() {
        Some(crate::app::forwarding::up(ctx, manifest, project).await)
    } else {
        None
    };
    let forwarded =
        if ctx.settings.port_forward.enabled && matches!(up, Some(Up::Up | Up::Unasked(_))) {
            Grant::of(crate::app::forwarding::forwarded(ctx, manifest, project).await).port()
        } else {
            None
        };
    let reading = read_vpn(
        ctx.seams.engine.as_ref(),
        &ctx.settings.project,
        manifest,
        supported,
        ctx.settings.ip_echo.clone(),
        Told { up, forwarded },
    )
    .await;
    match reading {
        VpnReading::NotApplicable => None,
        VpnReading::Unavailable(reason) => Some(Panel::unavailable(reason)),
        VpnReading::Ready(tunnel) => Some(Panel::Ready(Vpn {
            exit_ip: tunnel.exit_ip,
            country: tunnel.country.unwrap_or_default(),
            forwarded_port: tunnel.forwarded_port,
            egress_matches: tunnel.egress_matches,
            guard_unasked: tunnel.guard_unasked,
        })),
    }
}

/// Each media-filing curator's queue depth and stuck count.
///
/// Each curator is asked for its queue through the adapter in front of it, the same way
/// the credentials check asks it. One whose adapter cannot be asked yet or will not
/// answer is left out of the panel rather than failing it; only a stack that cannot be
/// read at all leaves the whole panel unavailable, since then there are no services to
/// ask.
pub(super) async fn queues(
    ctx: &Ctx,
    manifest: Result<&Manifest, &String>,
    project: Option<&Path>,
) -> (Panel<Vec<Queue>>, Vec<(String, Answered)>) {
    let manifest = match manifest {
        Ok(manifest) => manifest,
        Err(reason) => return (Panel::unavailable(reason.clone()), Vec::new()),
    };
    let targets = curator_targets(ctx, &host_fillers(ctx, manifest, project)).await;

    let read = futures_util::future::join_all(targets.iter().map(|target| async move {
        let service = target.asked.as_ref()?;
        Some((target.name.clone(), service.queue().await))
    }))
    .await;

    let mut depths = Vec::new();
    // The items as well as the depths. A number says how much is queued and
    // cannot say which of it is stuck or why, which is what the queue check is
    // for — and asking each service twice for the same page would be a second
    // round of requests for an answer already in hand.
    let mut answers = Vec::new();
    for (name, answered) in read.into_iter().flatten() {
        match answered {
            Ok(read) => {
                let depth = QueueDepth::of(&read);
                depths.push(Queue {
                    service: name.clone(),
                    depth: depth.total,
                    stuck: depth.stuck,
                });
                answers.push((name, Answered::Queue(read.items)));
            }
            // Silence is not an empty queue, and the check is told so rather than
            // left to infer health from an absence.
            Err(_) => answers.push((name, Answered::Unreachable)),
        }
    }
    (Panel::Ready(depths), answers)
}

/// How much of the volume holding `path` is free, as a reading of this refresh.
///
/// A volume that could not be attributed to any mount reports a zero total, and its
/// free space is then unknown rather than zero: "cannot read the volume" and "the
/// disk is full" are opposite things to an operator and must not render alike.
pub(super) async fn free(ctx: &Ctx, root: &Path) -> Reading<u64> {
    let facts = ctx.seams.filesystem.describe(root).await;
    if facts.total == 0 {
        Reading::Unknown
    } else {
        Reading::Known(facts.available)
    }
}

/// Whether imports into the data volume link, from the empirical probe.
pub(super) async fn linking(ctx: &Ctx, root: &Path) -> Hardlink {
    hardlink_of(&test_link(ctx.seams.filesystem.as_ref(), root).await)
}

/// The storage picture: how much is free, whether imports link, and when it fills.
///
/// The exhaustion comes from the free space against the rate downloads are landing
/// at (`download_rate`), so a stalled queue projects no exhaustion rather than one
/// that never arrives — and it is worked out on every refresh, from whichever free
/// space reading is current, because the rate is read every refresh.
pub(super) fn storage(
    free: Reading<u64>,
    config_free: Reading<u64>,
    hardlink: Hardlink,
    download_rate: u64,
) -> Storage {
    // Exhaustion is the free space divided by the rate it is draining at: a rate of
    // zero divides to no estimate rather than an infinite one, and a volume that
    // could not be read projects nothing rather than a wrong time.
    let exhaustion = match free {
        Reading::Known(bytes) => eta(bytes, download_rate),
        Reading::Stale(_) | Reading::Unknown => None,
    };
    Storage {
        free,
        config_free,
        exhaustion,
        hardlink,
    }
}

/// The dashboard's hardlink status from the empirical probe: it links, it copies,
/// or it could not be established — an unwritable location or an unconfirmed link
/// is never reported as a met guarantee.
pub(super) fn hardlink_of(linked: &Linked) -> Hardlink {
    match linked {
        Linked::Yes { .. } => Hardlink::Linking,
        Linked::No => Hardlink::Copying,
        Linked::Unwritable { .. } | Linked::Unconfirmed => Hardlink::Unknown,
    }
}

/// Observe every service the stack declares, and every container running under the
/// project that it does not — a plugin's among them — or the reason neither could be
/// read.
///
/// The reason is the operator-facing summary of whatever went wrong — an
/// unreadable stack, an engine that would not answer — so the panel that carries
/// it says something an operator can act on rather than a bare failure.
pub(super) async fn observe(
    ctx: &Ctx,
    manifest: Result<&Manifest, &String>,
) -> Result<Engine, String> {
    let manifest = manifest.map_err(Clone::clone)?;
    let profiles: Vec<String> = manifest.profile_ids();
    let working = Working::now(ctx);
    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_err(|err| err.problem().summary)?;
    let working = working.or_now(ctx);
    let halted = crate::app::engine::halted::load(ctx);
    let beside = crate::app::plugins::read_beside(ctx, manifest);
    let mut services = survey_beside(
        manifest,
        &beside,
        &profiles,
        &containers,
        &halted,
        ctx.settings.supported(),
    );
    let on_their_way = working.on_their_way(&mut services);
    Ok(Engine {
        services,
        undeclared: crate::docker::undeclared_beside(
            manifest,
            &beside.services,
            &containers,
            &halted,
        ),
        on_their_way,
    })
}
