//! The subtitle finder as the operator reads it, after what a subtitles command asked of
//! it: where it stands, read from its own answers and its last test fetch.

use lemonfiber_contract::capabilities::subtitles::fetch;

use super::super::Ctx;
use super::proving::{self, Proved, TestFetch, Unanswered};
use super::Watching;
use crate::app::SubtitlesAction;
use crate::error::Problem;
use crate::model::{
    ItemFetched, Proof, ProofState, SubtitleProviderRead, SubtitlesReport, SubtitlesState,
};
use crate::ports::service::{
    Failure, MissingSubtitles, SubtitleLanguages, SubtitleProviderState, SubtitledItem,
};

/// What the finder's own answers come to before its last test fetch is read.
enum Standing {
    /// No provider is in use, or a curator is not watched; why, in the operator's words.
    Unconfigured(String),
    /// The language profile is unset.
    NoProfile,
    /// A provider in use is not working; why, in the operator's words.
    Degraded(String),
    /// The finder did not answer; why, in its own words.
    Unanswered(String),
    /// Everything a test fetch needs is in place.
    Proving,
}

/// What the finder answered of its providers, and where it stands.
struct Read {
    /// Each provider it offers.
    providers: Vec<SubtitleProviderRead>,
    /// Where it stands.
    standing: Standing,
}

/// Do what `action` asks of the subtitle finder, and answer where it stands after.
///
/// # Errors
///
/// Where the stack or the record of what is installed cannot be read.
pub(crate) async fn answered(
    ctx: &Ctx,
    action: SubtitlesAction,
) -> Result<crate::app::Outcome, Box<Problem>> {
    if matches!(action, SubtitlesAction::Languages) {
        return Ok(crate::app::Outcome::SubtitleLanguages(
            crate::model::SubtitleLanguagesReport::of(&crate::settings::subtitle_languages(ctx)),
        ));
    }
    let (_, _, fillers) = super::super::read_managed(ctx)?;
    Ok(crate::app::Outcome::Subtitles(
        answered_with(ctx, &fillers, action).await,
    ))
}

/// Do what `action` asks of the subtitle finder `fillers` names, and answer where it stands
/// after.
pub(crate) async fn answered_with(
    ctx: &Ctx,
    fillers: &crate::wiring::Fillers,
    action: SubtitlesAction,
) -> SubtitlesReport {
    let profile = crate::settings::subtitle_languages(ctx);
    let Some(watching) = super::watching(fillers).into_iter().next() else {
        return unasked(
            ctx,
            None,
            profile,
            Standing::Unconfigured(NO_FINDER.to_owned()),
        );
    };
    let finder_id = watching.asker.id.clone();
    let Some(finder) = super::finder(ctx, watching.asker).await else {
        let why = Standing::Unanswered(UNREACHED.to_owned());
        return unasked(ctx, Some(finder_id), profile, why);
    };
    let finder = finder.as_ref();
    let fetched = match acted(ctx, fillers, finder, &watching, action, &profile).await {
        Ok(fetched) => fetched,
        Err(Unanswered(why)) => {
            return unasked(ctx, Some(finder_id), profile, Standing::Unanswered(why));
        }
    };
    let read = read(finder, &watching, &profile).await;
    let missing = finder.missing().await.ok();
    let kept = handing_proved(ctx, &finder_id);
    reported(
        ctx,
        Some(finder_id),
        profile,
        read,
        missing,
        kept.as_ref(),
        fetched,
    )
}

/// Do what `action` asks of `finder`: nothing for a read, the fetches for a fetch, and the
/// proof for a proof, each only where the finder stands where it may be asked.
///
/// # Errors
///
/// Where the finder does not answer.
async fn acted(
    ctx: &Ctx,
    fillers: &crate::wiring::Fillers,
    finder: &dyn fetch::Fills,
    watching: &Watching<'_>,
    action: SubtitlesAction,
    profile: &SubtitleLanguages,
) -> Result<Vec<ItemFetched>, Unanswered> {
    match action {
        SubtitlesAction::Show | SubtitlesAction::Languages => Ok(Vec::new()),
        SubtitlesAction::Fetch { item } => match read(finder, watching, profile).await.standing {
            Standing::Proving | Standing::Degraded(_) => {
                super::fetching::fetched_now(ctx, fillers, finder, watching, item, profile).await
            }
            _ => Ok(Vec::new()),
        },
        SubtitlesAction::Prove => {
            if !ctx.dry_run {
                proving::rehanded(ctx, finder, &crate::settings::subtitle_providers(ctx)).await?;
            }
            if !matches!(
                read(finder, watching, profile).await.standing,
                Standing::Proving
            ) {
                return Ok(Vec::new());
            }
            let item = proving::picked(ctx, fillers, finder, watching, profile).await?;
            if ctx.dry_run {
                return Ok(item
                    .map(|item| ItemFetched {
                        item,
                        outcome: crate::model::FetchOutcome::Rehearsed,
                    })
                    .into_iter()
                    .collect());
            }
            let finder_id = &watching.asker.id;
            Ok(proving::tested(ctx, finder_id, finder, item, profile)
                .await
                .into_iter()
                .collect())
        }
    }
}

/// What `finder` answers of its providers and every curator `watching` names, against
/// `profile`.
async fn read(
    finder: &dyn fetch::Fills,
    watching: &Watching<'_>,
    profile: &SubtitleLanguages,
) -> Read {
    let offered = match finder.providers().await {
        Ok(offered) => offered,
        Err(Failure::Unsupported { .. }) => {
            return Read {
                providers: Vec::new(),
                standing: Standing::Unconfigured(NO_PROVIDER_SAID.to_owned()),
            };
        }
        Err(failure) => {
            return Read {
                providers: Vec::new(),
                standing: Standing::Unanswered(failure.to_string()),
            };
        }
    };
    let providers: Vec<SubtitleProviderRead> = offered
        .into_iter()
        .map(|provider| SubtitleProviderRead {
            in_use: provider.state != SubtitleProviderState::Off,
            name: provider.name,
            paid: provider.paid,
            account: provider.account,
            state: provider.state,
        })
        .collect();
    let standing = standing(finder, watching, profile, &providers).await;
    Read {
        providers,
        standing,
    }
}

/// Where `finder`, offering `providers`, stands against `profile` and every curator
/// `watching` names, short of its last test fetch.
async fn standing(
    finder: &dyn fetch::Fills,
    watching: &Watching<'_>,
    profile: &SubtitleLanguages,
    providers: &[SubtitleProviderRead],
) -> Standing {
    if !providers.iter().any(|provider| provider.in_use) {
        return Standing::Unconfigured(NO_PROVIDER.to_owned());
    }
    for (curator, which, at) in &watching.curators {
        match finder.watching(*which).await {
            Ok(held)
                if held.enabled && held.keyed && held.host == at.host && held.port == at.port => {}
            Ok(_) => return Standing::Unconfigured(format!("{} is not watched", curator.name)),
            Err(failure) => return Standing::Unanswered(failure.to_string()),
        }
    }
    if profile.codes.is_empty() {
        return Standing::NoProfile;
    }
    let failing: Vec<&str> = providers
        .iter()
        .filter(|provider| provider.in_use && failing(&provider.state))
        .map(|provider| provider.name.as_str())
        .collect();
    if failing.is_empty() {
        Standing::Proving
    } else {
        Standing::Degraded(format!("not working: {}", failing.join(", ")))
    }
}

/// Whether a provider answering `state` is not working.
const fn failing(state: &SubtitleProviderState) -> bool {
    matches!(
        state,
        SubtitleProviderState::Refused { .. }
            | SubtitleProviderState::RateLimited { .. }
            | SubtitleProviderState::Unavailable { .. }
    )
}

/// The finder's last test fetch, as kept by its id.
fn handing_proved(ctx: &Ctx, finder_id: &str) -> Option<Proved> {
    super::handing::read_kept(ctx).proved.remove(finder_id)
}

/// The report where the finder could not be asked, or did not answer: `standing` says why.
fn unasked(
    ctx: &Ctx,
    finder: Option<String>,
    profile: SubtitleLanguages,
    standing: Standing,
) -> SubtitlesReport {
    let read = Read {
        providers: Vec::new(),
        standing,
    };
    reported(ctx, finder, profile, read, None, None, Vec::new())
}

/// The report of a finder that answered `read` and `missing`, none where it did not say,
/// whose last test fetch came to
/// `kept`, after a command that fetched `fetched`.
fn reported(
    ctx: &Ctx,
    finder: Option<String>,
    profile: SubtitleLanguages,
    read: Read,
    missing: Option<Vec<MissingSubtitles>>,
    kept: Option<&Proved>,
    fetched: Vec<ItemFetched>,
) -> SubtitlesReport {
    let checked = kept.map(|kept| kept.checked);
    let unproven = |why: String| Proof {
        state: ProofState::Unproven,
        checked,
        against: against(kept),
        why: Some(why),
    };
    let (state, proof) = match read.standing {
        Standing::Unconfigured(why) => (SubtitlesState::Unconfigured, unproven(why)),
        Standing::NoProfile => (SubtitlesState::NoProfile, unproven(NO_PROFILE.to_owned())),
        Standing::Degraded(why) => (SubtitlesState::Degraded, unproven(why)),
        Standing::Unanswered(why) => (
            SubtitlesState::Unproven,
            Proof {
                state: ProofState::Unknown,
                ..unproven(why)
            },
        ),
        Standing::Proving => match kept {
            Some(kept) if kept.languages != profile.codes => (
                SubtitlesState::Unproven,
                unproven(PROFILE_CHANGED.to_owned()),
            ),
            Some(
                kept @ Proved {
                    came_to: TestFetch::Placed { .. },
                    ..
                },
            ) => (
                proved_state(ctx, missing.as_deref()),
                Proof {
                    state: ProofState::Working,
                    checked,
                    against: against(Some(kept)),
                    why: None,
                },
            ),
            Some(Proved {
                came_to: TestFetch::Unplaced { why, .. },
                ..
            }) => (SubtitlesState::Unproven, unproven(why.clone())),
            None => (
                SubtitlesState::Unproven,
                unproven(proving::NOT_RUN.to_owned()),
            ),
        },
    };
    SubtitlesReport {
        state,
        finder,
        languages: profile.codes,
        providers: read.providers,
        missing: missing.unwrap_or_default(),
        proof,
        fetched,
        rehearsed: ctx.dry_run,
    }
}

/// Where a proved finder stands: fetching while a fetch runs, complete where it answers no
/// item missing a wanted language, and ready otherwise, as where it does not say.
fn proved_state(ctx: &Ctx, missing: Option<&[MissingSubtitles]>) -> SubtitlesState {
    if super::fetching::running(ctx) {
        SubtitlesState::Fetching
    } else if missing.is_some_and(<[MissingSubtitles]>::is_empty) {
        SubtitlesState::Complete
    } else {
        SubtitlesState::Ready
    }
}

/// What the proof runs against: the item of the last test fetch, where one was picked.
fn against(kept: Option<&Proved>) -> String {
    let item = kept.and_then(|kept| match &kept.came_to {
        TestFetch::Placed { item } => Some(item.clone()),
        TestFetch::Unplaced { item, .. } => item.clone(),
    });
    item.map_or_else(|| AGAINST.to_owned(), tested_item)
}

/// A test fetch for `item`, named.
fn tested_item(item: SubtitledItem) -> String {
    format!(
        "a test fetch for {} item {}",
        item.which.media_type(),
        item.id
    )
}

/// What the proof runs against where no item was picked.
const AGAINST: &str = "a test fetch for an item a watched curator holds a file of";

/// Why a stack with no subtitle finder watching a curator is unconfigured.
const NO_FINDER: &str = "no subtitle finder watches a curator";

/// Why a finder that cannot be asked over the subtitles contract is not proved.
const UNREACHED: &str = "the finder cannot be asked over the subtitles contract";

/// Why a finder that does not say which providers it uses is unconfigured.
const NO_PROVIDER_SAID: &str = "the finder does not say which subtitle providers it uses";

/// Why a finder using no provider is unconfigured.
const NO_PROVIDER: &str = "no subtitle provider is in use";

/// Why a finder is not proved while the profile is unset.
const NO_PROFILE: &str = "no subtitle language profile is set";

/// Why a test fetch held to another profile proves nothing now.
const PROFILE_CHANGED: &str = "the language profile changed since the last test fetch";

#[cfg(test)]
mod tests;
