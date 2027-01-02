//! Handing a subtitle finder the household's languages and the providers it may use.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::subtitles::fetch;
use serde::{Deserialize, Serialize};

use super::super::Ctx;
use crate::instant::Instant;
use crate::ports::service::{
    ChosenProviders, Failure, SubtitleLanguages, SubtitleProvider, SubtitleProviderState,
};

/// Why lemonfiber leaves a provider out of a finder's use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Skipped {
    /// It refused the credential the finder holds for it, and has not answered working
    /// since.
    Refused {
        /// Why, in the finder's words.
        why: String,
    },
    /// It turned the finder away for asking too often.
    RateLimited {
        /// When it may be asked again.
        until: Instant,
    },
}

/// What lemonfiber keeps of the subtitle providers, of the watched curators' libraries and
/// of each finder's last test fetch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kept {
    /// Each provider left out of use, by name.
    #[serde(default)]
    pub(crate) skipped: BTreeMap<String, Skipped>,
    /// When the watched curators' libraries were last read, in whole Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) libraries_read: Option<u64>,
    /// Each watched curator's library as it was last read, by the finder's id, then the
    /// curator's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) libraries: BTreeMap<String, BTreeMap<String, super::forgetting::Library>>,
    /// When the finders were last asked what they placed, in whole Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) placements_read: Option<u64>,
    /// What each finder placed that was still as it placed it when it was last read, by the
    /// finder's id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) placed: BTreeMap<String, super::placed::Known>,
    /// Each finder's last test fetch, by the finder's id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) proved: BTreeMap<String, super::proving::Proved>,
}

/// Hold `finder` to the household's languages: the setting's codes, or none while it is
/// unset. Nothing where the finder takes no language profile. Asked once
/// [`choose_providers`] found the finder takes the hand-over, so a rehearsal names it only
/// for a finder that does.
pub(super) async fn hold_languages(
    finder: &dyn fetch::Fills,
    profile: &SubtitleLanguages,
    rehearsing: bool,
) -> Option<crate::seed::State> {
    if rehearsing {
        return Some(rehearsed(finder, profile).await);
    }
    match finder.languages(profile).await {
        Ok(before) if before == *profile => Some(crate::seed::State::AlreadyWired),
        Ok(_) => Some(crate::seed::State::Wired),
        Err(Failure::Unsupported { .. }) => None,
        Err(failure) => Some(super::unreached(&failure)),
    }
}

/// What holding `finder` to `profile` would change, read without writing: what it holds
/// now beside `profile`, `not told` where it cannot say.
async fn rehearsed(finder: &dyn fetch::Fills, profile: &SubtitleLanguages) -> crate::seed::State {
    let held = match finder.held_languages().await {
        Ok(held) if held == *profile => return crate::seed::State::AlreadyWired,
        Ok(held) => listed(&held.codes),
        Err(Failure::Unsupported { .. }) => NOT_TOLD.to_owned(),
        Err(failure) => return super::unreached(&failure),
    };
    crate::seed::State::WouldWire {
        yours: Some(held),
        ours: Some(listed(&profile.codes)),
    }
}

/// What a rehearsal shows a finder holding where it cannot say which languages it holds.
const NOT_TOLD: &str = "not told";

/// Hand `finder` every provider it offers that needs neither a paid tier nor an account,
/// and those needing an account that `opted` names, never one needing a paid tier, less
/// each lemonfiber skips: one refused until it answers working again, and one rate-limited
/// until the instant it named. Nothing where the finder offers no provider choice.
pub(super) async fn choose_providers(
    ctx: &Ctx,
    finder: &dyn fetch::Fills,
    opted: &[String],
) -> Option<crate::seed::State> {
    let offered = match finder.providers().await {
        Ok(offered) => offered,
        Err(Failure::Unsupported { .. }) => return None,
        Err(failure) => return Some(super::unreached(&failure)),
    };
    let now = Instant::from_seconds(ctx.seconds());
    let skipped = remembered(read_kept(ctx).skipped, &offered, now);
    let chosen = chosen(&offered, opted, &skipped);
    let read = offered.clone();
    update(ctx, move |held| {
        held.skipped = remembered(std::mem::take(&mut held.skipped), &read, now);
    })
    .await;
    let in_use: Vec<String> = offered
        .iter()
        .filter(|provider| provider.state != SubtitleProviderState::Off)
        .map(|provider| provider.name.clone())
        .collect();
    if sorted(&in_use) == sorted(&chosen.names) {
        return Some(crate::seed::State::AlreadyWired);
    }
    if ctx.dry_run {
        return Some(crate::seed::State::WouldWire {
            yours: Some(listed(&in_use)),
            ours: Some(listed(&chosen.names)),
        });
    }
    Some(match finder.use_providers(&chosen).await {
        Ok(()) => crate::seed::State::Wired,
        Err(failure) => super::unreached(&failure),
    })
}

/// The providers to use of `offered`, in the finder's order, given what lemonfiber skips
/// once it read them, as [`remembered`] answers it.
pub(crate) fn chosen(
    offered: &[SubtitleProvider],
    opted: &[String],
    skipped: &BTreeMap<String, Skipped>,
) -> ChosenProviders {
    ChosenProviders {
        names: offered
            .iter()
            .filter(|provider| {
                !provider.paid && (!provider.account || opted.contains(&provider.name))
            })
            .filter(|provider| !skipped.contains_key(&provider.name))
            .map(|provider| provider.name.clone())
            .collect(),
    }
}

/// What lemonfiber skips once `offered` is read at `now`, from what it skipped before: a
/// provider answering working is skipped no longer, one refused or rate-limited is skipped
/// for that, a rate-limit whose instant has passed is dropped, and one answering anything
/// else is skipped as before.
pub(crate) fn remembered(
    mut skipped: BTreeMap<String, Skipped>,
    offered: &[SubtitleProvider],
    now: Instant,
) -> BTreeMap<String, Skipped> {
    for provider in offered {
        match &provider.state {
            SubtitleProviderState::Working => {
                skipped.remove(&provider.name);
            }
            SubtitleProviderState::Refused { why } => {
                skipped.insert(provider.name.clone(), Skipped::Refused { why: why.clone() });
            }
            SubtitleProviderState::RateLimited { until } => {
                skipped.insert(
                    provider.name.clone(),
                    Skipped::RateLimited { until: *until },
                );
            }
            SubtitleProviderState::Unavailable { .. } | SubtitleProviderState::Off => {}
        }
    }
    skipped.retain(|_, why| !matches!(why, Skipped::RateLimited { until } if now >= *until));
    skipped
}

/// `names`, in order.
fn sorted(names: &[String]) -> Vec<&str> {
    let mut sorted: Vec<&str> = names.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    sorted
}

/// `names` as a report shows them: comma-separated, or `none`.
fn listed(names: &[String]) -> String {
    if names.is_empty() {
        NONE.to_owned()
    } else {
        names.join(", ")
    }
}

/// What a report shows for an empty list.
const NONE: &str = "none";

/// What is kept of the subtitle providers: nothing where nothing is, or it cannot be read.
pub(crate) fn read_kept(ctx: &Ctx) -> Kept {
    kept_path(ctx)
        .map(|path| read_at(&path))
        .unwrap_or_default()
}

/// What the record at `path` keeps: nothing where nothing is, or it cannot be read.
fn read_at(path: &std::path::Path) -> Kept {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Make `change` to what is kept, read again and written while the record's hold is taken,
/// so a change another writer made meanwhile is kept: nothing on a rehearsal, where there
/// is nowhere to keep it, or where the hold cannot be taken.
pub(crate) async fn update(ctx: &Ctx, change: impl FnOnce(&mut Kept) + Send + 'static) {
    let (false, Some(path)) = (ctx.dry_run, kept_path(ctx)) else {
        return;
    };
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

/// Where what is kept of the subtitle providers lives.
fn kept_path(ctx: &Ctx) -> Option<std::path::PathBuf> {
    crate::app::targets::beside_env(ctx, crate::config::paths::SUBTITLES)
}

#[cfg(test)]
mod tests;
