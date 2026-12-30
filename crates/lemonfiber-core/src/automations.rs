//! The automations this stack runs beside its services, each read with its proof.
//!
//! A stack runs quality-profile sync wherever a filler of `quality.sync` is settled,
//! named by that filler's service id, and its proof is the read-back of the scores it
//! wrote, held against each curator it reaches. Cross-seeding and announce-driven grabbing
//! run wherever `torrent.crossseed` and `release.announce` are filled, each proved by its
//! own proof, kept from when it last ran.

use lemonfiber_contract::capabilities::quality::sync;
use lemonfiber_contract::capabilities::release::announce;
use lemonfiber_contract::capabilities::torrent::crossseed;

use crate::app::needing::Needed;
use crate::app::{Ctx, Outcome};
use crate::error::codes::{self, automation::NOT_RUN};
use crate::error::{Code, Problem};
use crate::model::{Automation, AutomationKind, AutomationsReport, Proof, ProofState, QualitySync};
use crate::ports::service::{not_yet, updating};
use crate::wiring::Filler;

mod announcing;
mod cleanup;
mod command;
mod crossseeding;
mod filtering;
#[cfg(test)]
mod fixtures;
mod kept;
pub(crate) mod metrics;
pub(crate) mod playback;
#[cfg(test)]
mod tests;

pub(crate) use cleanup::pressed as cleanup_pressed;
pub use cleanup::CleanupAction;
pub use command::{AnnounceAction, Automating, CrossSeedAction, WatchedAction};
#[cfg(test)]
pub(crate) use filtering::kept_as;
pub(crate) use filtering::{
    concerned as filters_concerned, foretold, handed as filters_handed, refiltered, unfilterable,
    with_owed, Settling, OPERATION as FILTERING,
};
pub use filtering::{
    Condition, DraftedFilter, DraftedLimit, FilterAction, FilterChange, Wanting, Which,
};
use kept::{Came, Proved};
pub use metrics::querying as metrics_query;
pub(crate) use metrics::rendering_seeded;
pub use metrics::MetricsAction;
pub(crate) use playback::taken_out;
pub use playback::{history_deletions, PlaybackStatsAction};

/// Every refusal an automation's request can be answered with.
pub const REFUSALS: [Code; 23] = [
    NOT_RUN,
    codes::automation::QUERY_REFUSED,
    codes::metrics::NO_SUCH_DASHBOARD,
    codes::metrics::NO_SUCH_RANGE,
    codes::cleanup::NO_WATCH_DATA,
    codes::cleanup::PLAN_CHANGED,
    codes::cleanup::NO_SUCH_PLAN,
    codes::cleanup::HELD,
    codes::announce::NO_LINE,
    codes::announce::NO_SUCH_FILTER,
    codes::announce::NO_FILTER_LIMIT,
    codes::announce::BAD_LIMIT,
    codes::announce::BAD_FILTER,
    codes::announce::FILTER_NAME_TAKEN,
    codes::announce::NO_SUCH_TRACKER,
    codes::announce::NO_SUCH_DESTINATION,
    codes::announce::FILTER_CHANGED,
    codes::announce::WATCHER_UNANSWERED,
    codes::announce::ALREADY_TAKEN_OVER,
    codes::announce::NOT_OURS,
    codes::announce::NO_FILTER_ID,
    codes::xseed::HALTED,
    codes::xseed::CROSS_DEVICE,
];

/// What a quality sync's proof runs against where it holds no curator.
const NO_CURATOR: &str = "the curators it holds to a preset";

/// Why a quality sync holding no curator is not proved.
const HOLDS_NONE: &str = "it holds no curator to a preset yet, so nothing has read its scores back";

/// What a quality sync's proof runs against where the preset chosen cannot be read.
const THE_PRESET: &str = "the preset chosen";

/// That `filler` cannot be tested, where it does not declare `needed`, the operation its test
/// asks, and what brings its plugin to it.
fn untestable(filler: &Filler, needed: &Needed) -> Option<Came> {
    if needed.reached_at(filler.declares(needed.capability, needed.major)) {
        return None;
    }
    let plugin = filler.brought_by().unwrap_or(&filler.id);
    let remedy = updating(plugin);
    let remedy: Vec<String> = std::iter::once(remedy.action)
        .chain(remedy.detail)
        .collect();
    Some(Came::Unproven {
        why: format!(
            "it cannot be tested: {}, as it declares no {}. {}",
            not_yet(plugin),
            needed.named(),
            remedy.join(": ")
        ),
    })
}

/// Test cross-seeding and announce-driven grabbing where this stack runs them, each only
/// where its last proof did not hold if `failing`: nothing on a rehearsal, or where the stack
/// cannot be read.
pub(crate) async fn tested(ctx: &Ctx, failing: bool) {
    if ctx.dry_run {
        return;
    }
    if let Ok((_, _, fillers)) = crate::seed::run::read_managed(ctx) {
        crossseeding::tested(ctx, &fillers, failing).await;
        announcing::tested(ctx, &fillers, failing).await;
    }
}

/// Hand the announce filters lemonfiber keeps to the watcher, and take each step still owed
/// it: why some of it is still to be done. None on a rehearsal, where all of it is done, or
/// where the stack cannot be read.
pub(crate) async fn filters_rehanded(ctx: &Ctx) -> Option<String> {
    if ctx.dry_run || !filtering::concerned(ctx) {
        return None;
    }
    let (_, _, fillers) = crate::seed::run::read_managed(ctx).ok()?;
    announcing::rehanded(ctx, &fillers).await
}

/// Why `run` cannot be put back for what the announce watcher holds, with what it was made
/// to; none where it changed no filter, it can be, or the watcher does not say.
pub(crate) async fn held_elsewhere(
    ctx: &Ctx,
    run: &[&crate::journal::Change],
) -> Option<(String, String)> {
    let filtered = |change: &&crate::journal::Change| {
        matches!(change.kind, crate::journal::Kind::Filtered { .. })
    };
    if !run.iter().any(filtered) {
        return None;
    }
    let (_, _, fillers) = crate::seed::run::read_managed(ctx).ok()?;
    announcing::held_elsewhere(ctx, &fillers, run).await
}

/// Each automation this stack runs, with whether it works.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
pub(crate) async fn listed(ctx: &Ctx) -> Result<AutomationsReport, Box<Problem>> {
    let (_, _, fillers) = crate::seed::run::read_managed(ctx)?;
    let mut automations = Vec::new();
    if let Some((syncer, _)) = fillers.filling(sync::CAPABILITY) {
        let proof = match crate::quality::run::load_selection(ctx) {
            Ok(selection) => syncing(&crate::seed::run::proved(ctx, &fillers, &selection).await),
            Err(problem) => Proof {
                state: ProofState::Unknown,
                checked: None,
                against: THE_PRESET.to_owned(),
                why: Some(problem.summary),
            },
        };
        automations.push(Automation {
            kind: AutomationKind::QualitySync,
            name: syncer.id.clone(),
            proof,
        });
    }
    for (capability, kind, proof) in [
        (
            crossseed::CAPABILITY,
            AutomationKind::CrossSeed,
            crossseeding::proof as fn(&Ctx) -> Proof,
        ),
        (
            announce::CAPABILITY,
            AutomationKind::Announce,
            announcing::proof,
        ),
    ] {
        if let Some((filler, _)) = fillers.filling(capability) {
            automations.push(Automation {
                kind,
                name: filler.id.clone(),
                proof: proof(ctx),
            });
        }
    }
    if playback::runs(&fillers) {
        if let Some((server, _)) =
            fillers.filling(lemonfiber_contract::capabilities::media::serve::CAPABILITY)
        {
            automations.push(Automation {
                kind: AutomationKind::PlaybackStats,
                name: server.id.clone(),
                proof: playback::proof(ctx),
            });
        }
    }
    if cleanup::runs(&fillers) {
        automations.push(Automation {
            kind: AutomationKind::Cleanup,
            name: crate::PRODUCT.to_owned(),
            proof: cleanup::proof(ctx),
        });
    }
    if let Some(proof) = metrics::proof(ctx).await {
        automations.push(Automation {
            kind: AutomationKind::Metrics,
            name: crate::PRODUCT.to_owned(),
            proof,
        });
    }
    Ok(AutomationsReport { automations })
}

/// The refusal of a command asking `automation`, which runs on `capability`, where nothing
/// fills it.
fn not_run(automation: &str, capability: &str) -> Box<Problem> {
    refused(
        NOT_RUN,
        automation,
        format!("nothing in this stack fills {capability}"),
    )
}

/// The refusal `code` of a command asking `automation`, with why.
fn refused(code: Code, automation: &str, why: String) -> Box<Problem> {
    Box::new(
        Problem::declared(code, format!("lemonfiber did not ask {automation}: {why}"))
            .with_detail(why),
    )
}

/// What `asked` asks of the automations, as the outcome a dispatch answers: [`listed`], one
/// automation shown, run or proved, or a member's own viewing history.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read, nothing fills the
/// automation asked for, what it was asked is refused, or the record of viewing cannot be
/// read or written.
pub(crate) async fn asked(ctx: &Ctx, asked: Automating) -> Result<Outcome, Box<Problem>> {
    match asked {
        Automating::List => listed(ctx).await.map(Outcome::Automations),
        Automating::CrossSeed(action) => crossseeding::answered(ctx, action).await,
        Automating::Announce(action) => announcing::answered(ctx, action).await,
        Automating::PlaybackStats(action) => playback::answered(ctx, action).await,
        Automating::Cleanup(action) => cleanup::answered(ctx, action).await,
        Automating::Metrics(action) => metrics::answered(ctx, action).await,
        Automating::Watched(action) => watched(ctx, action),
    }
}

/// What a member asks of their own viewing history, as the outcome a dispatch answers.
fn watched(ctx: &Ctx, asked: WatchedAction) -> Result<Outcome, Box<Problem>> {
    match asked {
        WatchedAction::Show { member } => playback::watched(ctx, &member),
        WatchedAction::Hide { member, hidden } => playback::hidden(ctx, &member, hidden),
    }
    .map(Outcome::ViewingHistory)
}

/// A quality sync's proof, from the read-back against each curator it holds: working
/// where every curator's held, unproven where any curator's has not, and otherwise
/// unknown where any could not be told; checked when the least recent of them ran, and
/// absent where any never has.
pub(crate) fn syncing(curators: &[QualitySync]) -> Proof {
    if curators.is_empty() {
        return Proof {
            state: ProofState::Unproven,
            checked: None,
            against: NO_CURATOR.to_owned(),
            why: Some(HOLDS_NONE.to_owned()),
        };
    }
    let against = curators
        .iter()
        .map(|one| one.proof.against.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let checked = curators
        .iter()
        .map(|one| one.proof.checked)
        .collect::<Option<Vec<u64>>>()
        .and_then(|every| every.into_iter().min());
    let first = |state: ProofState| curators.iter().find(|one| one.proof.state == state);
    let short = first(ProofState::Unproven)
        .map(|one| (ProofState::Unproven, one))
        .or_else(|| first(ProofState::Unknown).map(|one| (ProofState::Unknown, one)));
    let (state, why) = short.map_or((ProofState::Working, None), |(state, one)| {
        let why = one.proof.why.as_deref().unwrap_or_default();
        (state, Some(format!("{}: {why}", one.curator)))
    });
    Proof {
        state,
        checked,
        against,
        why,
    }
}
