//! What the media server itself keeps of when a title was last played, asked where the record
//! may be missing a play: a candidate stays one only where the server speaks for every account
//! the record names and holds no play of it within the idle days.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::media::serve;

use super::super::playback;
use super::choosing::{Held, Played};
use super::gathering::{Doubt, Gap, Read};
use crate::app::needing::LAST_PLAYED;
use crate::app::Ctx;
use crate::instant::{Instant, DAY};
use crate::model::{CleanupCandidate, CleanupHeldBack, CleanupTitle};
use crate::ports::media::Kind;
use crate::ports::service::{EpisodeNumbers, TitleAsked, TitlePlays};
use crate::wiring::Fillers;

/// Why a title is held back where the media server could not be asked.
const UNREACHED: &str = "the media server could not be asked when it was last played";

/// Why a title is held back where the media server's plugin cannot be asked for it yet.
const NOT_ASKED: &str = "the media server's plugin is from before it could be asked when a title \
    was last played; update it";

/// Why a title is held back where the media server holds none of it.
const NOT_HELD: &str = "the media server holds no title by its catalogue reference to say when it \
    was last played";

/// Why a title is held back where the media server does not say all of it.
const NOT_WHOLE: &str = "the media server does not say when each account last played it";

/// What the media server cannot tell of any title it bore out.
const LIMIT: &str = "the media server was asked whether these titles were played while nobody \
    listened; one that was watched for the first time then and marked as unplayed afterwards \
    leaves no trace there";

/// How many titles the media server is asked after at once.
const AT_ONCE: usize = 20;

/// What a candidate comes to by what the media server keeps.
enum Weight {
    /// Nobody played it within the idle days; it was last played then.
    Idle(Instant),
    /// Somebody did.
    Recent,
    /// The media server does not say.
    Unknown,
}

/// The titles whose candidates still stand, and those held back.
pub(super) struct Stood {
    /// Each title with a candidate left.
    pub(super) titles: Vec<CleanupTitle>,
    /// Each title the media server does not say enough of, by why.
    pub(super) held_back: Vec<CleanupHeldBack>,
    /// What the media server cannot tell of them, where it was asked.
    pub(super) limit: Option<String>,
}

/// `titles` as the media server bears them out, where `doubt` says a play may be missing.
///
/// # Errors
///
/// Where it bears out none of them and does not say enough of one.
pub(super) async fn borne_out(
    ctx: &Ctx,
    fillers: &Fillers,
    (read, doubt): (&Read, &Doubt),
    titles: Vec<CleanupTitle>,
) -> Result<Stood, Gap> {
    let asked: Vec<(CleanupTitle, &Held)> = titles
        .into_iter()
        .filter_map(|title| holding(read, &title).map(|held| (title, held)))
        .collect();
    let (said, unasked) = said(ctx, fillers, &asked).await;
    let mut said = said.into_iter();
    let mut stood = Vec::new();
    let mut held_back: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (title, held) in asked {
        let name = title.title.clone();
        let (left, why) = match said.next() {
            Some(Some(plays)) => {
                let (left, unknown) = weighed(ctx, read, (title, held), &plays);
                (left, unknown.then(|| NOT_WHOLE.to_owned()))
            }
            Some(None) => (None, Some(NOT_HELD.to_owned())),
            None => (None, unasked.clone()),
        };
        stood.extend(left);
        if let Some(why) = why {
            held_back.entry(why).or_default().push(name);
        }
    }
    if stood.is_empty() && !held_back.is_empty() {
        let whys: Vec<String> = held_back
            .iter()
            .map(|(why, titles)| format!("{why} ({} of the titles)", titles.len()))
            .collect();
        return Err(Gap {
            why: doubt.said(&whys.join(", and ")),
            unasked: unasked.is_some(),
        });
    }
    Ok(Stood {
        limit: Some(LIMIT.to_owned()),
        titles: stood,
        held_back: held_back
            .into_iter()
            .map(|(why, titles)| CleanupHeldBack {
                why: doubt.said(&why),
                titles,
                from: doubt.from,
            })
            .collect(),
    })
}

/// What the media server keeps of each of `asked`, in their order as far as it answered, and
/// why it did not answer the rest, where it did not.
async fn said(
    ctx: &Ctx,
    fillers: &Fillers,
    asked: &[(CleanupTitle, &Held)],
) -> (Vec<Option<TitlePlays>>, Option<String>) {
    let mut said = Vec::new();
    if asked.is_empty() {
        return (said, None);
    }
    if !LAST_PLAYED.met_among(fillers) {
        return (said, Some(NOT_ASKED.to_owned()));
    }
    let Some(server) = playback::server(ctx).await else {
        return (said, Some(UNREACHED.to_owned()));
    };
    for some in asked.chunks(AT_ONCE) {
        match said_at_once(server.as_ref(), some).await {
            Ok(plays) => said.extend(plays),
            Err(why) => return (said, Some(why)),
        }
    }
    (said, None)
}

/// What `server` keeps of each of `asked`.
///
/// # Errors
///
/// Why it could not be asked, or that it did not answer for each of them.
async fn said_at_once(
    server: &dyn serve::Fills,
    asked: &[(CleanupTitle, &Held)],
) -> Result<Vec<Option<TitlePlays>>, String> {
    let titles: Vec<TitleAsked> = asked
        .iter()
        .map(|(_, held)| TitleAsked {
            kind: held.kind,
            reference: held.reference,
            title: held.title.clone(),
        })
        .collect();
    let said = server
        .last_played(&titles)
        .await
        .map_err(|failure| format!("{UNREACHED}: {failure}"))?;
    if said.len() == titles.len() {
        Ok(said)
    } else {
        Err(UNREACHED.to_owned())
    }
}

/// `title` as its curator holds it, among what was `read`.
fn holding<'a>(read: &'a Read, title: &CleanupTitle) -> Option<&'a Held> {
    read.held.iter().find(|held| {
        held.curator == title.curator && held.kind == title.kind && held.id == title.id
    })
}

/// `title`, which its curator holds as `held`, with each candidate that `plays` bears out, where
/// any is left, and whether they do not say enough of one.
fn weighed(
    ctx: &Ctx,
    read: &Read,
    (mut title, held): (CleanupTitle, &Held),
    plays: &TitlePlays,
) -> (Option<CleanupTitle>, bool) {
    let whole = plays.whole
        && read
            .accounts
            .iter()
            .all(|account| plays.accounts.contains(account));
    let ours = heard(read, held);
    let mut unknown = false;
    let kind = title.kind;
    title.candidates.retain_mut(|candidate| {
        match weight(ctx, (kind, &*candidate), (whole, plays), &ours) {
            Weight::Idle(at) => {
                candidate.evidence.last_played = candidate.evidence.last_played.max(at);
                true
            }
            Weight::Recent => false,
            Weight::Unknown => {
                unknown = true;
                false
            }
        }
    });
    ((!title.candidates.is_empty()).then_some(title), unknown)
}

/// When the record last heard each account play each item of a title.
type Heard<'a> = BTreeMap<(Option<EpisodeNumbers>, &'a str), Instant>;

/// When each account last played each item of `held`, as the record holds it.
fn heard<'a>(read: &'a Read, held: &Held) -> Heard<'a> {
    let mut heard = Heard::new();
    let of = |play: &&Played| play.kind == held.kind && play.reference == held.reference;
    for play in read.played.iter().filter(of) {
        let last = heard
            .entry((play.episode, play.account.as_str()))
            .or_insert(play.heard);
        *last = (*last).max(play.heard);
    }
    heard
}

/// What `candidate` comes to by `plays`, which speak for every account the server holds and
/// the record names where `whole`, held against when the record `heard` each account last.
fn weight(
    ctx: &Ctx,
    (kind, candidate): (Kind, &CleanupCandidate),
    (whole, plays): (bool, &TitlePlays),
    heard: &Heard<'_>,
) -> Weight {
    let items: Vec<Option<EpisodeNumbers>> = match kind {
        Kind::Movies => vec![None],
        Kind::Tv => candidate.episodes.iter().copied().map(Some).collect(),
    };
    let idle = u64::from(crate::settings::cleanup_idle_days(ctx)) * DAY;
    let last = plays
        .plays
        .iter()
        .filter(|play| items.contains(&play.episode))
        .map(|play| play.at)
        .max();
    if last.is_some_and(|at| ctx.stamp().since(at) < idle) {
        return Weight::Recent;
    }
    let held = items
        .iter()
        .flatten()
        .all(|episode| plays.episodes.contains(episode));
    let agrees = heard
        .iter()
        .filter(|((item, _), _)| items.contains(item))
        .all(|((item, account), heard)| {
            plays.plays.iter().any(|play| {
                !play.by_name
                    && play.episode == *item
                    && play.account == *account
                    && play.at.later(DAY) >= *heard
            })
        });
    match last {
        Some(at) if whole && held && agrees => Weight::Idle(at),
        _ => Weight::Unknown,
    }
}
