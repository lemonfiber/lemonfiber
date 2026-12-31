//! Proving a quality sync from the curator's own answers: what the catalogue gives each
//! curator's preset, read from the sync, held to the custom formats and scores the curator
//! answers over `library.curate`.
//!
//! What lemonfiber wrote, confirmed and rehearsed for each curator is kept beside the
//! environment file, so a read-back can tell a sync that has not run yet from one that
//! failed, and a curator something else writes from one that drifted.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::library::curate;
use lemonfiber_contract::capabilities::quality::sync;

use super::{holding, keyed, syncer, Ctx, Holding, Restarting};
use crate::instant::Instant;
use crate::model::{Proof, ProofState, QualitySync, SyncDiff, SyncState};
use crate::ports::service::{Catalogued, CustomFormats, Failure, Intended, Scored, Syncing};
use crate::quality::sync::{diff, differences, missed, state, took_up, Kept};
use crate::quality::Selection;
use crate::wiring::{Filler, Fillers};

/// What is said of a curator the sync's last run failed for.
const FAILED: &str = "the last sync of it failed, and `lemonfiber doctor` says why";

/// What a proof against one curator names it as.
fn against(curator: &str) -> String {
    format!("{curator}'s custom formats and scores")
}

/// Where every curator a quality sync holds to `selection` stands, read now.
///
/// Each curator is read on its own, so one that does not answer leaves the others
/// read. A read-back that confirms a curator is kept as its confirmation. Where the
/// secrets the sync's words are masked against cannot be read, nothing is asked and every
/// curator is answered unconfigured with why, so no word of the sync's is shown unmasked.
pub(crate) async fn proved(
    ctx: &Ctx,
    fillers: &Fillers,
    selection: &Selection,
) -> Vec<QualitySync> {
    let secrets = match super::masked::held(ctx) {
        Ok(secrets) => secrets,
        Err(why) => return unmasked(ctx, fillers, &why),
    };
    let kept = read_kept(ctx);
    let mut confirmed = Vec::new();
    let mut found = Vec::new();
    for holding in holding(fillers) {
        let Some(syncer) = syncer(ctx, fillers, holding.asker).await else {
            found.extend(unasked(ctx, &holding));
            continue;
        };
        let adapter = sync::Adapter(syncer.adapter().clone());
        let failed = failed(ctx, &syncer);
        for (curator, which, at) in &holding.curators {
            let media_type = which.media_type().to_owned();
            let Some(asked) = keyed(ctx, curator, *which, at, selection) else {
                found.push(keyless(ctx, curator, media_type));
                continue;
            };
            let catalogued = adapter.intended(&asked).await;
            let mine = kept.get(&curator.id).copied().unwrap_or_default();
            let account = match (catalogued, unconfirmed(mine)) {
                (Ok(Catalogued::Unreadable { why }), true) => {
                    match read_curator(ctx, fillers, curator, &secrets).await {
                        Ok(_) if took_up(failed, mine.written) => {
                            let why = format!("{FAILED}: {}", unreadable(&why, &secrets));
                            unproven(curator, media_type, SyncState::Failed, why, ctx)
                        }
                        Ok(_) => waiting(curator, media_type, &why, &secrets, ctx),
                        Err((standing, why)) => unproved(curator, media_type, standing, why, ctx),
                    }
                }
                (catalogued, _) => {
                    match read_one(ctx, fillers, curator, catalogued, &secrets).await {
                        Ok((held, intended, _)) => {
                            held_to(ctx, curator, media_type, &held, &intended, mine, failed)
                        }
                        Err((standing, why)) => unproved(curator, media_type, standing, why, ctx),
                    }
                }
            };
            if account.state == SyncState::InSync {
                confirmed.push((curator.id.clone(), account.proof.checked));
            }
            found.push(account);
        }
    }
    update(ctx, move |kept| {
        for (curator, checked) in confirmed {
            kept.entry(curator).or_default().confirmed = checked;
        }
    })
    .await;
    found
}

/// When the last run of the service `syncer` syncs through started, where that run failed.
pub(super) fn failed(ctx: &Ctx, syncer: &Restarting) -> Option<u64> {
    crate::app::scheduled::kept_for(ctx, syncer.upstream())
        .last
        .filter(|run| !run.succeeded())
        .map(|run| run.started.seconds())
}

/// Whether lemonfiber wrote for a curator, as `mine` keeps it, and no read-back has
/// confirmed it since.
fn unconfirmed(mine: Kept) -> bool {
    match (mine.written, mine.confirmed) {
        (Some(written), Some(confirmed)) => confirmed < written,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

/// `curator`, filing `media_type`, waiting for the sync to run since lemonfiber wrote for
/// it, its catalogue unread as the sync said in `why`, masked against `secrets`: proven
/// nothing, since there is nothing yet to hold the curator to.
pub(super) fn waiting(
    curator: &Filler,
    media_type: String,
    why: &str,
    secrets: &[String],
    ctx: &Ctx,
) -> QualitySync {
    let why = format!(
        "the quality sync has not run against it since lemonfiber wrote, and {}",
        unreadable(why, secrets)
    );
    unproven(curator, media_type, SyncState::Waiting, why, ctx)
}

/// `curator`, filing `media_type`, standing as `standing` for `why`: proven nothing, since
/// there is nothing to hold it to.
fn unproven(
    curator: &Filler,
    media_type: String,
    standing: SyncState,
    why: String,
    ctx: &Ctx,
) -> QualitySync {
    let account = unproved(curator, media_type, standing, why, ctx);
    QualitySync {
        proof: Proof {
            state: ProofState::Unproven,
            ..account.proof
        },
        ..account
    }
}

/// Every curator `holding` holds, answered unconfigured because its sync cannot be asked
/// yet.
pub(super) fn unasked(ctx: &Ctx, holding: &Holding<'_>) -> Vec<QualitySync> {
    let why = format!("{} cannot be asked yet", holding.asker.name);
    holding
        .curators
        .iter()
        .map(|(curator, which, _)| {
            let media_type = which.media_type().to_owned();
            unproved(
                curator,
                media_type,
                SyncState::Unconfigured,
                why.clone(),
                ctx,
            )
        })
        .collect()
}

/// `curator`, filing `media_type`, answered unconfigured because lemonfiber holds no key
/// for it.
pub(super) fn keyless(ctx: &Ctx, curator: &Filler, media_type: String) -> QualitySync {
    let why = format!("lemonfiber holds no key for {}", curator.name);
    unproved(curator, media_type, SyncState::Unconfigured, why, ctx)
}

/// Every curator a quality sync holds, answered unconfigured because the secrets its words
/// are masked against could not be read, `why` being the core's own words.
pub(super) fn unmasked(ctx: &Ctx, fillers: &Fillers, why: &str) -> Vec<QualitySync> {
    holding(fillers)
        .iter()
        .flat_map(|holding| holding.curators.iter())
        .map(|(curator, which, _)| {
            unproved(
                curator,
                which.media_type().to_owned(),
                SyncState::Unconfigured,
                format!("nothing the quality sync answers can be shown: {why}"),
                ctx,
            )
        })
        .collect()
}

/// Where the sync stands with `curator`, holding `held` to `intended`, given what was
/// `mine` kept of it and when the sync's last run started where it `failed`.
pub(super) fn held_to(
    ctx: &Ctx,
    curator: &Filler,
    media_type: String,
    held: &Scored,
    intended: &Intended,
    mine: Kept,
    failed: Option<u64>,
) -> QualitySync {
    let checked = ctx.seconds();
    let found = differences(held, intended);
    let ran = intended.ran.map(Instant::seconds);
    let missed = missed(failed, ran);
    let standing = state(!found.is_empty(), mine, ran, missed);
    QualitySync {
        curator: curator.name.clone(),
        media_type,
        state: standing,
        diff: diff(held, intended, crate::settings::quality_prune(ctx)),
        proof: proof(&curator.name, standing, checked, &found, (ran, missed)),
        differences: found,
        applied: None,
    }
}

/// The curator's answer, the catalogue's and the client the curator answered through, or
/// where the sync stands without them and why, anything the sync said masked against
/// `secrets`.
pub(super) async fn read_one(
    ctx: &Ctx,
    fillers: &Fillers,
    curator: &Filler,
    catalogued: Result<Catalogued, Failure>,
    secrets: &[String],
) -> Result<(Scored, Intended, curate::Adapter), (SyncState, String)> {
    let intended = match catalogued {
        Ok(Catalogued::Read { intended }) => intended,
        Ok(Catalogued::Unreadable { why }) => {
            return Err((SyncState::SourceUnavailable, unreadable(&why, secrets)))
        }
        Err(Failure::Unsupported { .. }) => {
            return Err((
                SyncState::Unconfigured,
                "the quality sync's adapter does not say what the catalogue gives a preset"
                    .to_owned(),
            ))
        }
        Err(failure) => {
            return Err((
                SyncState::SourceUnavailable,
                format!(
                    "the quality sync did not answer: {}",
                    super::masked::said(&failure.to_string(), secrets)
                ),
            ))
        }
    };
    let (held, curate) = read_curator(ctx, fillers, curator, secrets).await?;
    Ok((held, intended, curate))
}

/// Why the catalogue could not be read, as the sync said it in `why`, masked against
/// `secrets`.
pub(super) fn unreadable(why: &str, secrets: &[String]) -> String {
    format!(
        "the quality catalogue could not be read: {}",
        super::masked::said(why, secrets)
    )
}

/// The custom formats and scores `curator` holds and the client it answered through, or
/// where the sync stands without them and why, anything it said masked against `secrets`.
pub(super) async fn read_curator(
    ctx: &Ctx,
    fillers: &Fillers,
    curator: &Filler,
    secrets: &[String],
) -> Result<(Scored, curate::Adapter), (SyncState, String)> {
    let Some(curate) = super::super::curating::curated(ctx, fillers, curator).await else {
        return Err((
            SyncState::Unconfigured,
            format!("{} cannot be asked yet", curator.name),
        ));
    };
    match curate.custom_formats().await {
        Ok(held) => Ok((held, curate)),
        Err(Failure::Unsupported { .. }) => Err((
            SyncState::Unconfigured,
            format!(
                "{}'s adapter does not read its custom formats",
                curator.name
            ),
        )),
        Err(failure) => Err((
            SyncState::Unreached,
            format!(
                "{}'s custom formats could not be read: {}",
                curator.name,
                super::masked::said(&failure.to_string(), secrets)
            ),
        )),
    }
}

/// A curator's account where nothing could be held to the catalogue.
pub(super) fn unproved(
    curator: &Filler,
    media_type: String,
    standing: SyncState,
    why: String,
    ctx: &Ctx,
) -> QualitySync {
    QualitySync {
        curator: curator.name.clone(),
        media_type,
        state: standing,
        diff: SyncDiff::default(),
        differences: Vec::new(),
        proof: Proof {
            state: ProofState::Unknown,
            checked: Some(ctx.seconds()),
            against: against(&curator.name),
            why: Some(why),
        },
        applied: None,
    }
}

/// The proof a read-back at `checked` comes to, given when the sync last `ran` against the
/// curator and when a failed run `missed` it.
fn proof(
    curator: &str,
    standing: SyncState,
    checked: u64,
    found: &[String],
    (ran, missed): (Option<u64>, Option<u64>),
) -> Proof {
    let why = match standing {
        SyncState::InSync => None,
        SyncState::Waiting if ran.is_none() => {
            Some("the quality sync has not run against it yet".to_owned())
        }
        SyncState::Waiting => {
            Some("the quality sync has not run against it since lemonfiber wrote".to_owned())
        }
        SyncState::Failed if missed.is_some() => Some(format!("{FAILED}: {}", found.join("; "))),
        SyncState::Conflict => Some(format!(
            "something else writes it: after a read-back confirmed it, {}",
            found.join("; ")
        )),
        _ => Some(found.join("; ")),
    };
    Proof {
        state: if why.is_none() {
            ProofState::Working
        } else {
            ProofState::Unproven
        },
        checked: Some(checked),
        against: against(curator),
        why,
    }
}

/// Note that lemonfiber wrote the preset for `curator` now.
pub(super) async fn written(ctx: &Ctx, curator: &str) {
    let (curator, at) = (curator.to_owned(), ctx.seconds());
    update(ctx, move |kept| {
        kept.entry(curator).or_default().written = Some(at);
    })
    .await;
}

/// Note that a rehearsal computed a diff for `curator` now: kept on a rehearsal too, since
/// it is lemonfiber's own record of what it showed and writes nothing to the stack.
pub(super) async fn previewed(ctx: &Ctx, curator: &str) {
    let (curator, at) = (curator.to_owned(), ctx.seconds());
    if let Some(path) = kept_path(ctx) {
        kept_at(path, move |kept| {
            kept.entry(curator).or_default().previewed = Some(at);
        })
        .await;
    }
}

/// What is kept of each curator, by its id: none where nothing is, or it cannot be read.
pub(super) fn read_kept(ctx: &Ctx) -> BTreeMap<String, Kept> {
    kept_path(ctx)
        .map(|path| read_at(&path))
        .unwrap_or_default()
}

/// What the record at `path` keeps of each curator: none where nothing is, or it cannot be
/// read.
fn read_at(path: &std::path::Path) -> BTreeMap<String, Kept> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Make `change` to what is kept, read again and written while the record's hold is taken,
/// so a change another writer made meanwhile is kept: nothing on a rehearsal, where there
/// is nowhere to keep it, or where the hold cannot be taken.
async fn update(ctx: &Ctx, change: impl FnOnce(&mut BTreeMap<String, Kept>) + Send + 'static) {
    let (false, Some(path)) = (ctx.dry_run, kept_path(ctx)) else {
        return;
    };
    kept_at(path, change).await;
}

/// Make `change` to the record at `path`, read again and written while its hold is taken:
/// nothing where the hold cannot be taken.
async fn kept_at(
    path: std::path::PathBuf,
    change: impl FnOnce(&mut BTreeMap<String, Kept>) + Send + 'static,
) {
    let _ = tokio::task::spawn_blocking(move || {
        let hold = crate::config::held::Hold::taken(&path);
        let mut kept = read_at(&path);
        change(&mut kept);
        hold.map(|_hold| {
            crate::config::store::write(&path, &serde_json::to_string(&kept).unwrap_or_default())
        })
    })
    .await;
}

/// Where what is kept of each curator lives.
fn kept_path(ctx: &Ctx) -> Option<std::path::PathBuf> {
    crate::app::targets::beside_env(ctx, crate::config::paths::QUALITY_SYNC)
}

#[cfg(test)]
mod tests;
