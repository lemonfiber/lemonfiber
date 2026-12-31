//! What library cleanup reads before it weighs anything: the record of playback with each
//! play placed on its title as the media server did when it played, the household's requests, and each title a
//! curator holds that somebody played, with its files.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::library::curate;

use super::super::playback::{self, Listening};
use super::choosing::{Asked, Held, Played, Unplaced};
use crate::app::Ctx;
use crate::instant::{Instant, DAY};
use crate::ports::media::Kind;
use crate::ports::service::{
    CuratorId, EpisodeNumbers, Failure, HouseholdRequest, MediaStatus, Medium, RequestStatus,
    NOT_ASKED_AGAIN,
};
use crate::wiring::Fillers;

/// Why history being off keeps cleanup from choosing.
const HISTORY_OFF: &str = "members' history is off, so whose plays protect an item cannot be told";

/// What makes the record doubtful where no stretch nobody listened in does.
const UNNAMED: &str = "plays were heard that name no title, or may have been missed";

/// What a doubtful record keeps from being told, before the day it can again.
const DOUBTED: &str = "so whether one was of a film or an episode that looks unwatched cannot be \
    told; a plan can be drawn again from";

/// Why a play of a title no curator holds under that name keeps cleanup from choosing, before
/// the day it can again.
const UNPLACED: &str = "a play was heard whose title the media server did not place, and no title \
    held goes by its name, so which one it was of cannot be told; a plan can be drawn again from";

/// Why a recorder that hears nothing keeps cleanup from choosing.
const SILENT: &str = "the recorder does not hear the media server now, so what is played cannot \
    be told";

/// Why a backfill under way keeps cleanup from choosing.
const FILLING: &str = "what was played while the recorder did not listen is still being asked of \
    the media server; a plan can be drawn once the backfill is done";

/// Why a deletion cut off keeps cleanup from choosing.
const DELETING: &str = "a deletion of the viewing history was cut off, and the recorder finishes \
    it at its next wake";

/// How many seconds the proof of the record is gone by; the recorder runs it every day.
const PROOF_AGE: u64 = 2 * DAY;

/// Why a record of playback that cannot be read keeps cleanup from choosing.
const UNREADABLE: &str = "the record of playback could not be read";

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

/// Plays within the idle days that the record may be missing, or holds without a title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Doubt {
    /// The stretch nobody listened in, from and until, where that is why.
    pub(super) unheard: Option<(Instant, Instant)>,
    /// When every such play is past the idle days.
    pub(super) from: Instant,
}

impl Doubt {
    /// Why it keeps a plan back where the media server cannot settle it, for which `why` is
    /// the reason.
    pub(super) fn said(&self, why: &str) -> String {
        let cause = match self.unheard {
            None => UNNAMED.to_owned(),
            Some((from, until)) => {
                let since = if from == Instant::EPOCH {
                    String::new()
                } else {
                    format!("from {} ", from.said())
                };
                format!(
                    "nobody listened to the media server {since}until {}",
                    until.said()
                )
            }
        };
        format!("{cause}, and {why}, {DOUBTED} {}", self.from.said())
    }
}

/// Everything cleanup weighs, and each curator it could not read whole.
pub(super) struct Read {
    /// Every play placed on its title.
    pub(super) played: Vec<Played>,
    /// Every play whose title the media server did not say.
    pub(super) unplaced: Vec<Unplaced>,
    /// Every request.
    pub(super) asked: Vec<Asked>,
    /// Each title a curator holds that somebody played, with its files.
    pub(super) held: Vec<Held>,
    /// Each curator that could not be read whole, and why.
    pub(super) curators: Vec<Gap>,
    /// Each account a play is kept under.
    pub(super) accounts: BTreeSet<String>,
    /// The plays the record may be missing, where any would be within the idle days.
    pub(super) doubt: Option<Doubt>,
    /// How many times the history it was read from had been deleted.
    pub(super) deletions: u64,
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
    let proved = proof.checked.map(Instant::from_seconds);
    if let Some(proved) = proved.filter(|at| ctx.stamp().since(*at) > PROOF_AGE) {
        return Err(Gap::short(format!(
            "the record of playback was last proved {}",
            proved.said()
        )));
    }
    let plays = playback::plays(ctx).map_err(|_| Gap::unasked(UNREADABLE.to_owned()))?;
    heard(plays.listening)?;
    let doubt = unplaceable_until(ctx, plays.unsure).map(|from| Doubt {
        unheard: plays.unheard,
        from,
    });
    let accounts = plays.named.iter().map(|play| play.account.clone());
    let accounts = accounts.collect();
    let (played, unplaced) = placed(plays.named);
    let asked = asked(ctx, fillers).await?;
    let shelves = shelves(ctx, fillers, &played).await;
    if let Some(from) = unnamed_until(ctx, &unplaced, &shelves.names) {
        return Err(Gap::short(format!("{UNPLACED} {}", from.said())));
    }
    Ok(Read {
        played,
        unplaced,
        asked,
        held: shelves.held,
        curators: shelves.gaps,
        accounts,
        doubt,
        deletions: plays.deletions,
    })
}

/// Nothing where the recorder hears everything that is played.
///
/// # Errors
///
/// Where it does not, or what was played before is not filled in, saying which.
fn heard(listening: Listening) -> Result<(), Gap> {
    match listening {
        Listening::Whole => Ok(()),
        Listening::Silent(None) => Err(Gap::short(SILENT.to_owned())),
        Listening::Silent(Some(at)) => {
            Err(Gap::short(format!("{SILENT}; it last did {}", at.said())))
        }
        Listening::Filling => Err(Gap::short(FILLING.to_owned())),
        Listening::Deleting => Err(Gap::short(DELETING.to_owned())),
    }
}

/// When every play of `unplaced` that goes by none of the `names` held is past the idle days;
/// none where each goes by one or is past them.
fn unnamed_until(
    ctx: &Ctx,
    unplaced: &[Unplaced],
    names: &BTreeSet<(Kind, String)>,
) -> Option<Instant> {
    let last = unplaced
        .iter()
        .filter(|play| !names.contains(&(play.kind, playback::called(&play.name))))
        .map(|play| play.heard)
        .max();
    unplaceable_until(ctx, last.map(|at| at.earlier(at.seconds() % DAY)))
}

/// When no play heard on the day that starts at `unnamed`, the last on which one named no
/// title, is within the idle days any more; none where that is past.
pub(crate) fn unplaceable_until(ctx: &Ctx, unnamed: Option<Instant>) -> Option<Instant> {
    let idle = u64::from(crate::settings::cleanup_idle_days(ctx));
    let from = unnamed?.later((idle + 1) * DAY);
    (ctx.stamp() < from).then_some(from)
}

/// Each play placed on the title and the item it was of when it played, and each film or
/// episode the media server did not say the title of.
fn placed(plays: Vec<playback::PlayKept>) -> (Vec<Played>, Vec<Unplaced>) {
    let mut played = Vec::new();
    let mut unplaced = Vec::new();
    for play in plays {
        let item = play.item;
        let kind = match item.medium {
            Medium::Film => Kind::Movies,
            Medium::Episode => Kind::Tv,
            Medium::Series | Medium::Other => continue,
        };
        match place(item.medium, play.reference, item.episode) {
            Some(place) => played.push(Played {
                kind: place.kind,
                reference: place.reference,
                episode: place.episode,
                heard: play.heard,
                account: play.account,
                finished: play.finished,
            }),
            None => unplaced.push(Unplaced {
                kind,
                name: item.series.unwrap_or(item.title),
                heard: play.heard,
            }),
        }
    }
    (played, unplaced)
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

/// What the curators of video hold.
struct Shelves {
    /// Each title that somebody played, with its files.
    held: Vec<Held>,
    /// What each title goes by, played or not.
    names: BTreeSet<(Kind, String)>,
    /// Each curator that could not be read whole, and why.
    gaps: Vec<Gap>,
}

/// What each curator of video holds, those titles with their files that are among `played`.
async fn shelves(ctx: &Ctx, fillers: &Fillers, played: &[Played]) -> Shelves {
    let referenced: BTreeSet<(Kind, i64)> = played
        .iter()
        .map(|play| (play.kind, play.reference))
        .collect();
    let mut shelves = Shelves {
        held: Vec::new(),
        names: BTreeSet::new(),
        gaps: Vec::new(),
    };
    for target in crate::app::targets::curator_targets(ctx, fillers).await {
        let Some(kind) = target.kind.and_then(crate::ports::media::TitleKind::video) else {
            continue;
        };
        let Some(curator) = target.asked else {
            let why = format!("{} could not be asked", target.name);
            shelves.gaps.push(Gap::unasked(why));
            continue;
        };
        let titles = titles(
            curator.as_ref(),
            &target.id,
            (kind, &referenced),
            &mut shelves.names,
        );
        match titles.await {
            Ok(titles) => shelves.held.extend(titles),
            Err(failure) => shelves.gaps.push(curator_gap(&target.name, &failure)),
        }
    }
    shelves
}

/// Each title of `kind` `curator`, filed as `id`, holds that is among `referenced`, with
/// its files; what each title it holds goes by is noted among `names`.
async fn titles(
    curator: &dyn curate::Fills,
    id: &str,
    (kind, referenced): (Kind, &BTreeSet<(Kind, i64)>),
    names: &mut BTreeSet<(Kind, String)>,
) -> Result<Vec<Held>, Failure> {
    let mut held = Vec::new();
    for found in curator.library(kind.into()).await? {
        names.insert((kind, playback::called(&found.title)));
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
        Failure::Remembered { .. } => Gap::short(format!("{name} {NOT_ASKED_AGAIN}")),
        _ => Gap::unasked(format!("{name} did not answer: {failure}")),
    }
}

#[cfg(test)]
mod tests;
