//! What library cleanup reads before it weighs anything: the record of playback with each
//! play placed on its title by the media server, the household's requests, and each title a
//! curator holds that somebody played, with its files.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use futures_util::future::OptionFuture;
use futures_util::stream::{self, StreamExt};
use lemonfiber_contract::capabilities::library::curate;
use lemonfiber_contract::capabilities::media::serve;

use super::choosing::{Asked, Held, Played, Unplaced};
use crate::app::Ctx;
use crate::instant::{Instant, DAY};
use crate::ports::media::Kind;
use crate::ports::service::{
    CuratorId, EpisodeNumbers, Failure, HouseholdRequest, MediaStatus, Medium, RequestStatus,
};
use crate::wiring::Fillers;

/// How many titles the media server is asked of at once.
const AT_ONCE: usize = 8;

/// Why history being off keeps cleanup from choosing.
const HISTORY_OFF: &str = "members' history is off, so whose plays protect an item cannot be told";

/// Why plays that name no title keep cleanup from choosing, before the day it can again.
const UNNAMED: &str = "plays were heard that name no title, so whether one was of a film or an \
    episode that looks unwatched cannot be told; a plan can be drawn again from";

/// Why a record of playback that cannot be read keeps cleanup from choosing.
const UNREADABLE: &str = "the record of playback could not be read";

/// Why a media server that cannot be asked keeps cleanup from choosing.
const SERVER_SILENT: &str = "the media server did not answer which title a play was of";

/// Why a request service that cannot be asked keeps cleanup from choosing.
const REQUESTS_SILENT: &str = "the request service did not answer what the household asked for";

/// Why nothing chosen from what cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Gap {
    /// Why, in the operator's words.
    pub(super) why: String,
    /// Whether what was not read could not be asked at all, rather than answered short.
    pub(super) unasked: bool,
}

impl Gap {
    /// What answered short, saying `why`.
    pub(super) const fn short(why: String) -> Self {
        Self {
            why,
            unasked: false,
        }
    }

    /// What could not be asked, saying `why`.
    const fn unasked(why: String) -> Self {
        Self { why, unasked: true }
    }
}

/// Everything cleanup weighs, and each curator it could not read whole.
pub(super) struct Read {
    /// Every play placed on its title.
    pub(super) played: Vec<Played>,
    /// Every play whose title the media server no longer says.
    pub(super) unplaced: Vec<Unplaced>,
    /// Every request.
    pub(super) asked: Vec<Asked>,
    /// Each title a curator holds that somebody played, with its files.
    pub(super) held: Vec<Held>,
    /// Each curator that could not be read whole, and why.
    pub(super) curators: Vec<Gap>,
    /// When the history it was read from had last been deleted.
    pub(super) deleted: Option<Instant>,
}

/// Whether this stack runs library cleanup: it records playback and a curator files video.
pub(super) fn runs(fillers: &Fillers) -> bool {
    super::super::playback::runs(fillers)
        && crate::seed::run::curators(fillers).iter().any(|curator| {
            curator
                .kind()
                .and_then(crate::ports::media::TitleKind::video)
                .is_some()
        })
}

/// Everything cleanup weighs, read now, or why it cannot choose.
pub(super) async fn read(ctx: &Ctx, fillers: &Fillers) -> Result<Read, Gap> {
    match crate::settings::members_history(ctx) {
        Ok(true) => {}
        Ok(false) => return Err(Gap::short(HISTORY_OFF.to_owned())),
        Err(why) => return Err(Gap::short(format!("{HISTORY_OFF}: {why}"))),
    }
    let proof = super::super::playback::proof(ctx);
    if proof.state != crate::model::ProofState::Working {
        return Err(Gap::short(format!(
            "the record of playback is not proved: {}",
            proof.why.unwrap_or_default()
        )));
    }
    let plays =
        super::super::playback::plays(ctx).map_err(|_| Gap::unasked(UNREADABLE.to_owned()))?;
    if let Some(from) = unplaceable_until(ctx, plays.unnamed) {
        return Err(Gap::short(format!("{UNNAMED} {}", from.said())));
    }
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let serving = manifest
        .as_ref()
        .map(|manifest| crate::app::targets::serving(ctx, manifest));
    let server = OptionFuture::from(serving)
        .await
        .flatten()
        .ok_or_else(|| Gap::unasked(SERVER_SILENT.to_owned()))?;
    let (played, unplaced) = placed(server, plays.named).await?;
    let asked = asked(ctx, fillers).await?;
    let (held, curators) = held(ctx, fillers, &played).await;
    Ok(Read {
        played,
        unplaced,
        asked,
        held,
        curators,
        deleted: plays.deleted,
    })
}

/// When no play heard on the day that starts at `unnamed`, the last on which one named no
/// title, is within the idle days any more; none where that is past.
pub(crate) fn unplaceable_until(ctx: &Ctx, unnamed: Option<Instant>) -> Option<Instant> {
    let idle = u64::from(crate::settings::cleanup_idle_days(ctx));
    let from = unnamed?.later((idle + 1) * DAY);
    (ctx.stamp() < from).then_some(from)
}

/// Each play placed on the title and the item it was of by `server`, and each it no longer
/// says the title of.
async fn placed(
    server: Arc<dyn serve::Fills>,
    plays: Vec<super::super::playback::PlayKept>,
) -> Result<(Vec<Played>, Vec<Unplaced>), Gap> {
    let ids: BTreeSet<String> = plays.iter().map(|play| play.item.id.clone()).collect();
    let answers: Vec<(String, Result<Option<Place>, Failure>)> = stream::iter(ids)
        .map(|id| {
            let server = Arc::clone(&server);
            async move {
                let answer = server.title(None, &id).await.map(|detail| {
                    detail.and_then(|detail| {
                        place(
                            detail.item.medium,
                            detail.item.reference,
                            detail.item.episode,
                        )
                    })
                });
                (id, answer)
            }
        })
        .buffer_unordered(AT_ONCE)
        .collect()
        .await;
    let mut places = BTreeMap::new();
    for (id, answer) in answers {
        places.insert(
            id,
            answer.map_err(|_| Gap::unasked(SERVER_SILENT.to_owned()))?,
        );
    }
    let mut played = Vec::new();
    let mut unplaced = Vec::new();
    for play in plays {
        let item = play.item;
        match places.get(&item.id).copied().flatten() {
            Some(place) => played.push(Played {
                kind: place.kind,
                reference: place.reference,
                episode: place.episode,
                heard: play.heard,
                account: Some(play.account),
                finished: play.finished,
            }),
            None => unplaced.push(Unplaced {
                name: item.series.unwrap_or(item.title),
                heard: play.heard,
            }),
        }
    }
    Ok((played, unplaced))
}

/// Where a play falls among the titles a curator holds.
#[derive(Debug, Clone, Copy)]
struct Place {
    /// The kind of media.
    kind: Kind,
    /// The catalogue reference of the film, or of the series.
    reference: i64,
    /// The episode; none for a film.
    episode: Option<EpisodeNumbers>,
}

/// Where an item the media server holds as `medium`, `reference` and `episode` falls, where
/// it is a film or an episode it says the reference and the numbers of.
fn place(medium: Medium, reference: Option<i64>, episode: Option<EpisodeNumbers>) -> Option<Place> {
    let reference = reference?;
    match medium {
        Medium::Film => Some(Place {
            kind: Kind::Movies,
            reference,
            episode: None,
        }),
        Medium::Episode => Some(Place {
            kind: Kind::Tv,
            reference,
            episode: Some(episode?),
        }),
        Medium::Series | Medium::Other => None,
    }
}

/// Every request the household made, or nothing where no request service is in the stack.
async fn asked(ctx: &Ctx, fillers: &Fillers) -> Result<Vec<Asked>, Gap> {
    if crate::app::targets::request_service(fillers).is_none() {
        return Ok(Vec::new());
    }
    let access = crate::app::targets::requests_from(ctx, fillers)
        .await
        .ok_or_else(|| Gap::unasked(REQUESTS_SILENT.to_owned()))?;
    let requests = access
        .requests
        .requests()
        .await
        .map_err(|failure| Gap::unasked(format!("{REQUESTS_SILENT}: {failure}")))?;
    Ok(requests.into_iter().map(asked_of).collect())
}

/// One request as cleanup weighs it.
fn asked_of(request: HouseholdRequest) -> Asked {
    let open = match request.request_status {
        Some(RequestStatus::Pending) | None => true,
        Some(RequestStatus::Approved) => matches!(
            request.media_status,
            None | Some(
                MediaStatus::Unknown
                    | MediaStatus::Pending
                    | MediaStatus::Processing
                    | MediaStatus::PartlyAvailable
            )
        ),
        Some(RequestStatus::Declined | RequestStatus::Failed | RequestStatus::Completed) => false,
    };
    Asked {
        kind: request.kind,
        item: request.item.map(CuratorId::from),
        member: request.member_id,
        made: request.made,
        open,
    }
}

/// Each title a curator of video holds that somebody played, with its files, and each
/// curator that could not be read whole.
async fn held(ctx: &Ctx, fillers: &Fillers, played: &[Played]) -> (Vec<Held>, Vec<Gap>) {
    let referenced: BTreeSet<(Kind, i64)> = played
        .iter()
        .map(|play| (play.kind, play.reference))
        .collect();
    let mut held = Vec::new();
    let mut gaps = Vec::new();
    for target in crate::app::targets::curator_targets(ctx, fillers).await {
        let Some(kind) = target.kind.and_then(crate::ports::media::TitleKind::video) else {
            continue;
        };
        let Some(curator) = target.asked else {
            gaps.push(Gap::unasked(format!("{} could not be asked", target.name)));
            continue;
        };
        match titles(curator.as_ref(), &target.id, kind, &referenced).await {
            Ok(titles) => held.extend(titles),
            Err(failure) => gaps.push(curator_gap(&target.name, &failure)),
        }
    }
    (held, gaps)
}

/// Each title of `kind` `curator`, filed as `id`, holds that is among `referenced`, with
/// its files.
async fn titles(
    curator: &dyn curate::Fills,
    id: &str,
    kind: Kind,
    referenced: &BTreeSet<(Kind, i64)>,
) -> Result<Vec<Held>, Failure> {
    let mut held = Vec::new();
    for found in curator.library(kind.into()).await? {
        let Some(reference) = found
            .reference
            .filter(|reference| referenced.contains(&(kind, *reference)))
        else {
            continue;
        };
        if found.has_file == Some(false) {
            continue;
        }
        let files = curator.files(kind, &found.id).await?;
        held.push(Held {
            curator: id.to_owned(),
            kind,
            id: found.id,
            title: found.title,
            reference,
            files,
        });
    }
    Ok(held)
}

/// Why the curator `name` could not be read whole, from `failure`.
fn curator_gap(name: &str, failure: &Failure) -> Gap {
    match failure {
        Failure::Unsupported { .. } => Gap::short(format!(
            "{name}'s adapter does not answer the files it holds"
        )),
        Failure::Unauthorised { .. } => {
            Gap::short(format!("{name} refused the key lemonfiber holds for it"))
        }
        _ => Gap::unasked(format!("{name} did not answer: {failure}")),
    }
}

#[cfg(test)]
mod tests;
