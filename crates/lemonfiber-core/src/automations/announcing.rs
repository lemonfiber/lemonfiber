//! Announce-driven grabbing, asked over `release.announce`: what the watcher answers, its
//! filters read again, a line replayed for the decision alone, and the proof of its wiring.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::release::announce;
use serde::{Deserialize, Serialize};

use super::{kept, Proved};
use crate::app::{AnnounceAction, Ctx, Outcome};
use crate::error::codes::announce::{NO_LINE, NO_SUCH_FILTER};
use crate::error::Problem;
use crate::instant::Instant;
use crate::model::{
    AnnounceReport, AnnounceState, FilterRead, Proof, ProofState, Reloaded, Replayed,
};
use crate::ports::service::{
    AnnounceChannel, AnnounceChannelState, AnnounceDecision, AnnounceDestination, AnnounceFilter,
    AnnounceReplay, Announcing as _, CredentialTaken, Failure,
};
use crate::wiring::Filler;

mod keeping;
mod proving;
#[cfg(test)]
mod tests;

/// The automation, as a refusal names it.
pub(super) const AUTOMATION: &str = "the announce watcher";

/// What the proof of announce-driven grabbing runs against.
const AGAINST: &str = "a known announce line of each tracker";

/// The longest announce line a replay takes, in bytes.
pub(crate) const LONGEST_LINE: usize = 4096;

/// How recently a channel delivered a line for the watcher to read watching, in seconds.
const WATCHING_WITHIN: u64 = crate::instant::HOUR;

/// What is kept of announce-driven grabbing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    /// What the last proof came to, where one has run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proved: Option<Proved>,
    /// When each filter was loaded, by name, in whole Unix seconds: when a read first
    /// answered it, or it was last read again.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    loaded: BTreeMap<String, u64>,
}

/// Answer an announce command.
///
/// # Errors
///
/// Where the stack cannot be read, nothing fills `release.announce`, or a replay names no
/// line or a filter the watcher has not loaded.
pub(crate) async fn answered(ctx: &Ctx, action: AnnounceAction) -> Result<Outcome, Box<Problem>> {
    let (_, _, fillers) = crate::seed::run::read_managed(ctx)?;
    let (filler, _) = fillers
        .filling(announce::CAPABILITY)
        .ok_or_else(|| super::not_run(AUTOMATION, announce::CAPABILITY))?;
    let watcher = asked(ctx, filler).await;
    let (mut reloaded, mut replayed, mut filtered) = (None, None, None);
    match (action, watcher.as_ref()) {
        (AnnounceAction::Show, _) => {}
        (AnnounceAction::Filter(action), _) => {
            filtered = Some(keeping::commanded(ctx, filler, watcher.as_ref(), action).await?);
        }
        (AnnounceAction::Prove | AnnounceAction::Reload, _) if ctx.dry_run => {}
        (AnnounceAction::Prove, _) => proving::prove(ctx, filler, watcher.as_ref()).await,
        (AnnounceAction::Reload, Some(watcher)) => reloaded = Some(reload(ctx, watcher).await),
        (AnnounceAction::Reload, None) => {
            reloaded = Some(Reloaded::Unanswered {
                why: unasked(filler),
            });
        }
        (
            AnnounceAction::Replay {
                line,
                tracker,
                filter,
            },
            watcher,
        ) => {
            let replay = AnnounceReplay {
                line,
                tracker,
                filter,
            };
            replayed = Some(if let Some(watcher) = watcher {
                self::replayed(watcher, &replay).await?
            } else {
                worded(&replay)?;
                Replayed::Unanswered {
                    why: unasked(filler),
                }
            });
        }
    }
    let mut report = report(ctx, filler, watcher.as_ref()).await;
    report.reloaded = reloaded;
    report.replayed = replayed;
    report.filtered = filtered;
    Ok(Outcome::Announce(report))
}

/// Run the proof where this stack watches announces, only where the last one did not hold if
/// `failing`.
pub(super) async fn tested(ctx: &Ctx, fillers: &crate::wiring::Fillers, failing: bool) {
    let Some((filler, _)) = fillers.filling(announce::CAPABILITY) else {
        return;
    };
    if failing && proof(ctx).state == ProofState::Working {
        return;
    }
    let watcher = asked(ctx, filler).await;
    proving::prove(ctx, filler, watcher.as_ref()).await;
}

/// Hand the filters lemonfiber keeps to the watcher and take each step still owed it: why some
/// of it is still to be done, or none where all of it is, or nothing here watches announces.
pub(super) async fn rehanded(ctx: &Ctx, fillers: &crate::wiring::Fillers) -> Option<String> {
    let (filler, _) = fillers.filling(announce::CAPABILITY)?;
    keeping::rehanded(ctx, filler, asked(ctx, filler).await.as_ref()).await
}

/// Why `run` cannot be put back for what the watcher holds, with what it was made to; none
/// where it can be, or the watcher does not say.
pub(super) async fn held_elsewhere(
    ctx: &Ctx,
    fillers: &crate::wiring::Fillers,
    run: &[&crate::journal::Change],
) -> Option<(String, String)> {
    let (filler, _) = fillers.filling(announce::CAPABILITY)?;
    let holds = super::filtering::holds_of(&asked(ctx, filler).await?)
        .await
        .ok()?;
    super::filtering::held_elsewhere(ctx, run, &holds.filters)
}

/// The watcher as the core asks it: over `release.announce`, and nothing where it cannot be
/// asked over it.
async fn asked(ctx: &Ctx, filler: &Filler) -> Option<announce::Adapter> {
    match crate::app::targets::spoken(ctx, filler, announce::CAPABILITY, announce::MAJOR).await {
        crate::app::targets::Spoken::Over(adapter) => Some(announce::Adapter(adapter)),
        crate::app::targets::Spoken::Unanswered | crate::app::targets::Spoken::Not => None,
    }
}

/// Why a watcher that cannot be asked was not.
fn unasked(filler: &Filler) -> String {
    format!(
        "{} cannot be asked over {}",
        filler.name,
        announce::CAPABILITY
    )
}

/// The proof kept of announce-driven grabbing.
pub(super) fn proof(ctx: &Ctx) -> Proof {
    let kept: Kept = kept::beside(ctx, crate::config::paths::ANNOUNCE);
    kept::proof(kept.proved.as_ref(), AGAINST)
}

/// Refuse a replay naming no line, or one longer than [`LONGEST_LINE`].
fn worded(replay: &AnnounceReplay) -> Result<(), Box<Problem>> {
    let why = if replay.line.trim().is_empty() {
        "no announce line was given".to_owned()
    } else if replay.line.len() > LONGEST_LINE {
        format!(
            "the line is {} bytes, and an announce line is at most {LONGEST_LINE}",
            replay.line.len()
        )
    } else {
        return Ok(());
    };
    Err(super::refused(NO_LINE, AUTOMATION, why))
}

/// The decision `watcher` makes of `replay`, grabbing nothing.
///
/// # Errors
///
/// Where the replay names no line, or a filter the watcher has not loaded.
async fn replayed(
    watcher: &announce::Adapter,
    replay: &AnnounceReplay,
) -> Result<Replayed, Box<Problem>> {
    worded(replay)?;
    if let Some(named) = &replay.filter {
        if let Ok(filters) = watcher.filters().await {
            if !filters.iter().any(|filter| &filter.name == named) {
                return Err(super::refused(
                    NO_SUCH_FILTER,
                    AUTOMATION,
                    format!("it has no filter named {named} loaded"),
                ));
            }
        }
    }
    Ok(decided(watcher.replay(replay).await))
}

/// A watcher's decision of a line, as the operator reads it.
fn decided(decision: Result<AnnounceDecision, Failure>) -> Replayed {
    match decision {
        Ok(AnnounceDecision::Caught { filter }) => Replayed::Caught { filter },
        Ok(AnnounceDecision::Uncaught { filters }) => Replayed::Uncaught { filters },
        Ok(AnnounceDecision::Unparsed) => Replayed::Unparsed,
        Err(Failure::Unsupported { detail, .. }) => Replayed::Unsupported { why: detail },
        Err(failure) => Replayed::Unanswered {
            why: failure.to_string(),
        },
    }
}

/// Read `watcher`'s filters again, each loaded now.
async fn reload(ctx: &Ctx, watcher: &announce::Adapter) -> Reloaded {
    match watcher.reload().await {
        Ok(filters) => {
            let now = ctx.seconds();
            let names: Vec<String> = filters.iter().map(|filter| filter.name.clone()).collect();
            kept::amend_beside(
                ctx,
                crate::config::paths::ANNOUNCE,
                move |kept: &mut Kept| {
                    for name in names {
                        kept.loaded.insert(name, now);
                    }
                },
            );
            Reloaded::Loaded {
                filters: filters.len(),
            }
        }
        Err(failure) => Reloaded::Unanswered {
            why: failure.to_string(),
        },
    }
}

/// Announce-driven grabbing as it stands.
async fn report(ctx: &Ctx, filler: &Filler, watcher: Option<&announce::Adapter>) -> AnnounceReport {
    let mut unread = Vec::new();
    let answered = match watcher {
        Some(watcher) => match watcher.filters().await {
            Ok(filters) => Some(filters),
            Err(why) => {
                unread.push(format!("the filters: {why}"));
                None
            }
        },
        None => {
            unread.push(unasked(filler));
            None
        }
    };
    let choices = match watcher {
        Some(watcher) if keeping::reached(filler) => watcher.choices().await.ok(),
        _ => None,
    };
    let unanswered = answered.is_none().then(|| unasked(filler));
    let kept = super::filtering::own(ctx, answered.as_deref());
    let (channels, held, unparsed, destinations) = match watcher {
        Some(watcher) => (
            kept::or_unread(watcher.channels().await, "the channels", &mut unread),
            kept::or_unread(watcher.held().await, "the matches held", &mut unread),
            kept::or_unread(
                watcher.unparsed().await,
                "the lines left unparsed",
                &mut unread,
            )
            .lines,
            kept::or_unread(
                watcher.destinations().await,
                "the destinations",
                &mut unread,
            ),
        ),
        None => Default::default(),
    };
    let proof = match unanswered.as_ref().filter(|_| !kept.is_empty()) {
        Some(why) => Proof {
            state: ProofState::Unknown,
            why: Some(format!(
                "nothing is grabbed through the filters lemonfiber keeps: {why}"
            )),
            ..proof(ctx)
        },
        None => proof(ctx),
    };
    let filters = keeping::beside(
        silences(ctx, answered.unwrap_or_default()),
        kept,
        unanswered.as_deref(),
    );
    let state = state(ctx, proof.state, &channels, &filters, &destinations);
    AnnounceReport {
        state,
        watcher: filler.id.clone(),
        proof,
        channels,
        filters,
        leaving: super::filtering::waiting(ctx),
        choices,
        held,
        unparsed,
        destinations,
        unread,
        reloaded: None,
        replayed: None,
        filtered: None,
        rehearsed: ctx.dry_run,
    }
}

/// Each filter, silent where it is enabled and has matched nothing over the silence window,
/// judged from when it was loaded where that is later; each newly answered filter is kept as
/// loaded now, and each no longer answered forgotten.
fn silences(ctx: &Ctx, filters: Vec<AnnounceFilter>) -> Vec<FilterRead> {
    let now = ctx.seconds();
    let window = crate::settings::announce_silence(ctx);
    let mut kept: Kept = kept::beside(ctx, crate::config::paths::ANNOUNCE);
    let loaded: BTreeMap<String, u64> = filters
        .iter()
        .map(|filter| {
            let at = kept.loaded.get(&filter.name).copied().unwrap_or(now);
            (filter.name.clone(), at)
        })
        .collect();
    if loaded != kept.loaded {
        let held = loaded.clone();
        kept::amend_beside(
            ctx,
            crate::config::paths::ANNOUNCE,
            move |kept: &mut Kept| {
                kept.loaded = held;
            },
        );
    }
    kept.loaded = loaded;
    filters
        .into_iter()
        .map(|filter| {
            let matched = filter.last_matched.map_or(0, Instant::seconds);
            let since = kept
                .loaded
                .get(&filter.name)
                .copied()
                .unwrap_or(now)
                .max(matched);
            FilterRead {
                silent: filter.enabled && now.saturating_sub(since) >= window,
                unlimited: filter.cap.is_none(),
                held: None,
                kept: None,
                filter,
            }
        })
        .collect()
}

/// Where announce-driven grabbing stands, from its proof, its channels, its filters and its
/// destinations.
fn state(
    ctx: &Ctx,
    proof: ProofState,
    channels: &[AnnounceChannel],
    filters: &[FilterRead],
    destinations: &[AnnounceDestination],
) -> AnnounceState {
    let connected = |channel: &&AnnounceChannel| channel.state == AnnounceChannelState::Connected;
    if proof != ProofState::Working {
        AnnounceState::Unproven
    } else if !channels.iter().any(|channel| connected(&channel)) {
        AnnounceState::Disconnected
    } else if channels.iter().any(|channel| !connected(&channel))
        || destinations
            .iter()
            .any(|one| !one.left && matches!(one.credential, CredentialTaken::Refused { .. }))
    {
        AnnounceState::Degraded
    } else if filters.iter().any(|one| one.filter.capped) {
        AnnounceState::Holding
    } else if channels.iter().any(|channel| {
        channel
            .last_line
            .is_some_and(|at| ctx.seconds().saturating_sub(at.seconds()) < WATCHING_WITHIN)
    }) {
        AnnounceState::Watching
    } else {
        AnnounceState::Ready
    }
}
