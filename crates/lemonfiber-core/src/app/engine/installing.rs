//! The parts the bundle installs that a form holds and this machine has never run: each
//! offered to `up` and `switch` as an install from the tree this build carries, offline,
//! through the plugin path any install takes.
//!
//! The offer is the yes. A rehearsal names it, a start answering it installs every part
//! it names before anything of the form is written or started, and a start answering
//! nothing, or an offer that has moved, writes and starts nothing at all.

use lemonfiber_bundled::{Pinned, PINNED};
use schemars::JsonSchema;
use serde::Serialize;

use crate::agreement::over;
use crate::app::plugins::moving_in::{uninstalled, Ran};
use crate::app::plugins::Consent;
use crate::app::Ctx;
use crate::doctor::Verdict;
use crate::error::codes::life::{
    OFFLINE_INSTALL_MOVED, OFFLINE_INSTALL_UNANSWERED, OFFLINE_INSTALL_UNHELD,
    OFFLINE_INSTALL_UNREAD,
};
use crate::error::{Problem, Remedy, State};
use crate::model::LifecycleReport;
use crate::plugin::{Proving, Verdict as ProofVerdict, Verification};
use crate::stack::closure::Plan;

/// Every refusal a start answering what it offers to install may meet, beside the offer
/// that moved.
pub const REFUSALS: [crate::error::Code; 3] = [
    OFFLINE_INSTALL_UNANSWERED,
    OFFLINE_INSTALL_UNHELD,
    OFFLINE_INSTALL_UNREAD,
];

/// An install of a part the bundle installs that a start offers, by the plugin and the
/// offer its install reads as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(rename = "UpInstallOffered")]
pub struct InstallOffered {
    /// The plugin the bundle installs, in place of the stack's own service of its id.
    pub plugin: String,
    /// The name its install's offer goes by, where it could be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<String>,
    /// Why no start installs it: its install could not be read, or letting it reach the core
    /// is the operator's to approve, installing it themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Every service its install has take a privileged shape, with what the shape gives.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taking: Vec<crate::plugin::Taking>,
    /// Its services that have to reach the core from behind their fence, with the one approval
    /// that lets them, which no start takes: it says why this one is not installed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reaching: Vec<crate::plugin::Reaching>,
    /// Every approval its install's reading lists, each given apart from the offer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub approvals: Vec<String>,
}

/// The yes to the installs a start offers: the offer it answers, and every approval their
/// readings list, given apart from that offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallsAgreed {
    /// The offer's name, as the start's rehearsal gave it.
    pub offer: String,
    /// Every approval given apart from the offer, as the installs' readings list them.
    pub approved: Vec<String>,
}

impl InstallsAgreed {
    /// The yes to `offer` with nothing approved apart from it.
    #[must_use]
    pub const fn to(offer: String) -> Self {
        Self {
            offer,
            approved: Vec::new(),
        }
    }
}

/// The offer `agreed` answers and the approvals it gives, or neither where there is none.
pub(crate) fn answering(agreed: Option<&InstallsAgreed>) -> (Option<&str>, &[String]) {
    agreed.map_or((None, &[]), |agreed| {
        (Some(agreed.offer.as_str()), agreed.approved.as_slice())
    })
}

/// Every install a start offers over a form, and the one offer that answers them all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offline {
    /// Each install on offer.
    pub installs: Vec<InstallOffered>,
    /// The offer the start answers, each plugin by its install's offer: none where an
    /// install could not be read, which no yes can take.
    pub offer: Option<String>,
    /// Each plugin whose install could be read, as it is recorded once installed.
    pub coming: Vec<crate::plugin::Installed>,
}

/// Every part the bundle installs that `plan` holds, whose plugin is not installed and
/// whose stack service has never run on this machine, in the order a start installs them:
/// nothing where the record of what is
/// installed cannot be read, since an install offered over one already there is one
/// nothing can take, nor where lemonfiber keeps no files of its own here, since nothing
/// is set up for an install to be made into.
async fn unrun(ctx: &Ctx, plan: &Plan) -> Vec<&'static Pinned> {
    if crate::app::targets::layout(ctx).is_none() {
        return Vec::new();
    }
    let Ok(register) = crate::app::plugins::read(ctx) else {
        return Vec::new();
    };
    let ran = Ran::here(ctx).await;
    let unrun = uninstalled(PINNED, register.installed())
        .into_iter()
        .filter(|one| {
            plan.services
                .iter()
                .any(|service| service == one.first_party.plugin)
        })
        .filter(|one| !ran.has_run(one.first_party.plugin))
        .collect();
    in_order(unrun)
}

/// `parts` in the order a start installs them: each after every other one among them
/// whose services provide a capability it asks for, since its proofs ask what that one
/// answers, and otherwise in the order given.
fn in_order(parts: Vec<&'static Pinned>) -> Vec<&'static Pinned> {
    let mut left: Vec<(&'static Pinned, Read)> =
        parts.into_iter().map(|one| (one, Read::of(one))).collect();
    let mut ordered = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let ready = left
            .iter()
            .position(|(_, one)| {
                !left
                    .iter()
                    .any(|(_, other)| !std::ptr::eq(one, other) && other.answers(one))
            })
            .unwrap_or_default();
        ordered.push(left.remove(ready).0);
    }
    ordered
}

/// What a part's manifest asks for and what its services provide.
struct Read {
    /// Every capability it asks for.
    asks: Vec<String>,
    /// Every capability its services provide.
    provides: Vec<String>,
}

impl Read {
    /// What `pinned`'s manifest says, and nothing where it does not read.
    fn of(pinned: &Pinned) -> Self {
        let manifest = lemonfiber_plugin::Manifest::from_toml(pinned.copy).ok();
        Self {
            asks: manifest
                .iter()
                .flat_map(|one| one.asking.iter().map(|ask| ask.capability.clone()))
                .collect(),
            provides: manifest
                .iter()
                .flat_map(|one| {
                    one.services
                        .iter()
                        .flat_map(|service| service.provides.clone())
                })
                .collect(),
        }
    }

    /// Whether it provides something `other` asks for.
    fn answers(&self, other: &Self) -> bool {
        other.asks.iter().any(|asked| self.provides.contains(asked))
    }
}

/// What a start offers to install over `plan`, each install read through the plugin path
/// beside every one offered before it, as answering installs them in turn: nothing where
/// every part the form holds is installed or has run here.
pub(crate) async fn offered(ctx: &Ctx, plan: &Plan) -> Option<Offline> {
    let mut installs = Vec::new();
    let mut before = Vec::new();
    for pinned in unrun(ctx, plan).await {
        let plugin = pinned.first_party.plugin;
        let read = crate::app::plugins::read_after(ctx, plugin, &before).await;
        let (mut taking, mut approvals) = (Vec::new(), Vec::new());
        let (mut reaching, mut never) = (Vec::new(), None);
        if let Some(install) = read.as_ref().ok().and_then(|one| one.install.as_ref()) {
            before.push(install.would.clone());
            taking = crate::plugin::taking(&install.would);
            approvals = install.would.asked(&taking);
            reaching = crate::plugin::reaching(&install.would);
            approvals.retain(|one| reaching.iter().all(|asked| asked.approval != *one));
            never = crate::app::plugins::granting::reaching::never_by_a_start(&install.would);
        }
        installs.push(InstallOffered {
            plugin: plugin.to_owned(),
            offer: read
                .as_ref()
                .ok()
                .filter(|_| never.is_none())
                .map(|installs| installs.agreement.clone().unwrap_or_default()),
            why: read.err().map(|problem| problem.summary).or(never),
            taking,
            reaching,
            approvals,
        });
    }
    if installs.is_empty() {
        return None;
    }
    let offer = installs.iter().all(|one| one.why.is_none()).then(|| {
        let words: Vec<&str> = installs
            .iter()
            .flat_map(|one| {
                [
                    one.plugin.as_str(),
                    one.offer.as_deref().unwrap_or_default(),
                ]
            })
            .collect();
        over(&words)
    });
    Some(Offline {
        installs,
        offer,
        coming: before,
    })
}

/// `plan` with what a start of it offers to install counted in its memory estimate, each
/// install on offer, and the offer that answers them all.
pub(crate) async fn offering(ctx: &Ctx, plan: Plan) -> (Plan, Vec<InstallOffered>, Option<String>) {
    match offered(ctx, &plan).await {
        Some(offline) => (
            super::estimating::counting(ctx, plan, &offline.coming),
            offline.installs,
            offline.offer,
        ),
        None => (plan, Vec::new(), None),
    }
}

/// What a start offers to install over `forms`, read through the plugin path: nothing where
/// every part they hold is installed or has run here.
///
/// # Errors
///
/// Where the forms cannot be resolved.
pub async fn offline(ctx: &Ctx, forms: &[String]) -> Result<Option<Offline>, Box<Problem>> {
    let (_, plan) = super::resolved(ctx, forms)?;
    Ok(offered(ctx, &plan).await)
}

/// What a start offers to install over `forms`, where they resolve: a start over forms
/// that do not is refused by the pre-flight it shares with every lifecycle command, in
/// that pre-flight's order, rather than here.
pub(crate) async fn pending(ctx: &Ctx, forms: &[String]) -> Option<Offline> {
    offline(ctx, forms).await.ok().flatten()
}

/// Answer the installs `offline` offers with `answered` and the approvals given apart from
/// it, `approved`: every install taken where it names the offer standing now and every
/// approval their readings list is given, refused where it names another, where no offer
/// stands, where an approval is missing or names nothing on offer, and still on offer,
/// handed back, where it names none.
///
/// # Errors
///
/// Where `answered` names an offer that has moved, where an install could not be read,
/// where an approval is missing or stray, where one refuses, and where one does not hold.
pub(crate) async fn answer(
    ctx: &Ctx,
    offline: Offline,
    answered: Option<&str>,
    approved: &[String],
) -> Result<Answered, Box<Problem>> {
    let Some(answered) = answered else {
        return Ok(Answered::Unanswered(offline));
    };
    let Some(standing) = offline.offer.as_deref() else {
        return Err(Box::new(unread(&offline)));
    };
    if answered != standing {
        return Err(Box::new(moved(answered, standing, &offline)));
    }
    let asked: Vec<(&str, &[String])> = offline
        .installs
        .iter()
        .map(|one| (one.plugin.as_str(), one.approvals.as_slice()))
        .collect();
    crate::app::plugins::all_approved(&asked, approved)?;
    let ctx = &ctx.clone().expecting(offline.coming);
    let mut services = Vec::new();
    for one in &offline.installs {
        let consent = Consent {
            agreement: one.offer.clone(),
            approved: one.approvals.clone(),
            ..Consent::default()
        };
        let installs = crate::app::plugins::from_this_build(ctx, &one.plugin, consent).await?;
        match installs.install {
            Some(install) if install.recorded => {
                services.extend(
                    install
                        .would
                        .services
                        .iter()
                        .map(|placed| placed.service.clone()),
                );
            }
            install => {
                let why = install
                    .map(|install| held_back(&install.proofs, install.verified.as_ref()))
                    .unwrap_or_default();
                return Err(Box::new(unheld(&one.plugin, &why)));
            }
        }
        ctx.narrator
            .say(&format!(
                "installed {} from this build, offline",
                one.plugin
            ))
            .await;
    }
    Ok(Answered::Installed(services))
}

/// What answering the installs a start offers came to.
#[derive(Debug)]
pub(crate) enum Answered {
    /// Nothing named the offer standing, which is handed back still on offer.
    Unanswered(Offline),
    /// Each service of every plugin installed, which the start that installed them does
    /// not judge again.
    Installed(Vec<String>),
}

/// What a start at boot starts while installs wait: every service the forms hold, those an
/// installed plugin brings into their profiles among them, but each
/// part awaiting its install and every service placed inside one's network, which Compose
/// would otherwise start with it. Nothing where no install waits.
///
/// Boot is no `up`: nobody is there to answer, and a machine left with nothing running
/// after a restart costs the household everything, so the rest of the forms start and
/// the waiting install is left for the operator to answer.
///
/// # Errors
///
/// Where the forms or the stack's topology cannot be resolved.
pub(crate) async fn without_waiting(
    ctx: &Ctx,
    forms: &[String],
) -> Result<Option<(Vec<String>, Offline)>, Box<Problem>> {
    let (manifest, plan) = super::resolved(ctx, forms)?;
    let Some(offline) = Box::pin(offered(ctx, &plan)).await else {
        return Ok(None);
    };
    let topology = crate::app::project::topology(ctx, &manifest)?;
    let left = left_out(
        offline
            .installs
            .iter()
            .map(|one| one.plugin.clone())
            .collect(),
        &topology.placed,
    );
    let installed = super::estimating::beside(ctx, &[]);
    let started = super::estimating::Running::of(ctx, &manifest, (&installed, &[]), &plan)
        .started_without(&left);
    Ok(Some((started, offline)))
}

/// `waiting`, and every service `placed` puts inside the network of one of them or of a
/// service already left out, which Compose would start along with it.
#[must_use]
pub(crate) fn left_out(
    mut waiting: Vec<String>,
    placed: &std::collections::BTreeMap<String, crate::topology::Placed>,
) -> Vec<String> {
    loop {
        let inside: Vec<String> = placed
            .iter()
            .filter_map(|(service, placed)| match placed {
                crate::topology::Placed::Inside(host) if waiting.contains(host) => {
                    Some(service.clone())
                }
                _ => None,
            })
            .filter(|service| !waiting.contains(service))
            .collect();
        if inside.is_empty() {
            return waiting;
        }
        waiting.extend(inside);
    }
}

/// The report of a start that wrote and started nothing, because it answered none of the
/// installs `offline` offers over `plan`.
#[must_use]
pub fn unstarted(action: &str, plan: Plan, offline: Offline) -> LifecycleReport {
    LifecycleReport {
        action: action.to_owned(),
        plan,
        command: Vec::new(),
        rehearsed: false,
        status: None,
        compose_said: None,
        services: Vec::new(),
        condition: None,
        stack_edits: Vec::new(),
        port_conflicts: Vec::new(),
        forwarding: None,
        secured: None,
        watched: None,
        switched: None,
        held: None,
        offer: offline.offer,
        unvetted: None,
        moves: Vec::new(),
        installing: offline.installs,
        guards: Vec::new(),
        swept: Vec::new(),
        networks_created: Vec::new(),
        networks_recreated: Vec::new(),
        passing: None,
        unwatched: None,
        left_over: Vec::new(),
        fencing: None,
        unfenced: Vec::new(),
        outside_fence: Vec::new(),
        unegressed: Vec::new(),
        waiting: Vec::new(),
        rendering: None,
        unrendered: Vec::new(),
        forwarded: None,
        first: crate::model::FirstStart::default(),
    }
}

/// A start that would install a part and was given no yes to it.
#[must_use]
pub(crate) fn unanswered(offline: &Offline) -> Problem {
    if offline.offer.is_none() {
        return unread(offline);
    }
    Problem::new(
        OFFLINE_INSTALL_UNANSWERED,
        format!(
            "Starting this installs {} from this build, and nobody agreed to it",
            plugins(offline)
        ),
        "Nothing of the form was written or started.",
        Remedy::new("Rehearse the start, and answer the install it offers"),
    )
    .in_state(State::Guided)
}

/// A start answering an offer that is not the one standing now.
fn moved(answered: &str, standing: &str, offline: &Offline) -> Problem {
    Problem::new(
        OFFLINE_INSTALL_MOVED,
        "That agreement was given for a different install",
        format!(
            "It answered {answered}, and a start now would install {}, which is offered as {}. \
             Nothing was installed, written or started.",
            plugins(offline),
            standing
        ),
        Remedy::new("Rehearse the start again, and answer the offer it gives now"),
    )
    .in_state(State::Guided)
}

/// A start answering an offer while an install it would take could not be read, so no
/// offer stands.
fn unread(offline: &Offline) -> Problem {
    let why: Vec<String> = offline
        .installs
        .iter()
        .filter_map(|one| one.why.as_ref().map(|why| format!("{}: {why}", one.plugin)))
        .collect();
    Problem::new(
        OFFLINE_INSTALL_UNREAD,
        format!(
            "Starting this installs {}, and no yes can take an install that could not be read",
            plugins(offline)
        ),
        format!(
            "{}. Nothing was installed, written or started.",
            why.join("; ")
        ),
        Remedy::new("Put right what stopped the read, and rehearse the start again"),
    )
    .in_state(State::Guided)
}

/// An install agreed to that did not hold, with `held_back`, what held it back.
fn unheld(plugin: &str, held_back: &[String]) -> Problem {
    let problem = Problem::new(
        OFFLINE_INSTALL_UNHELD,
        format!("The install of {plugin} from this build did not hold"),
        "It was put back, and nothing of the form was started.",
        Remedy::new(format!(
            "Run lemonfiber plugin install {plugin} to see what its proofs found, then start \
             the form again"
        )),
    )
    .in_state(State::Guided);
    if held_back.is_empty() {
        problem
    } else {
        problem.with_detail(held_back.join("; "))
    }
}

/// Every proof among `proofs` that failed or could not be run, and every check `verified`
/// says the install broke.
fn held_back(proofs: &[Proving], verified: Option<&Verification>) -> Vec<String> {
    let proofs = proofs.iter().filter_map(|one| match &one.came_to {
        Some(ProofVerdict::Failed { faults }) => {
            Some(format!("{}: {}", one.proof, faults.join(", ")))
        }
        Some(ProofVerdict::Unproven { why }) => Some(format!("{}: {why}", one.proof)),
        _ => None,
    });
    let checks = verified
        .into_iter()
        .flat_map(|verified| &verified.broke)
        .map(|broke| match &broke.now.verdict {
            Verdict::Fail(why) | Verdict::Warn(why) => {
                format!("{}: {}", broke.now.check, why.summary)
            }
            _ => format!("{}: {}", broke.now.check, broke.now.title),
        });
    proofs.chain(checks).collect()
}

/// The plugins `offline` offers, as a list a sentence reads.
#[must_use]
pub(crate) fn plugins(offline: &Offline) -> String {
    offline
        .installs
        .iter()
        .map(|one| one.plugin.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests;
