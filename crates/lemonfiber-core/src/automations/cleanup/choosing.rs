//! Which files library cleanup may remove, weighed from what the household played and asked
//! for: a file is a candidate only where every item it holds was played, nobody played any
//! of it within the idle days, no request for its title is open and nobody who asked for it
//! has left it unfinished within them.

use super::super::playback::called;
use crate::instant::Instant;
use crate::model::{CleanupCandidate, CleanupEvidence, CleanupFile, CleanupRule, CleanupTitle};
use crate::ports::media::Kind;
use crate::ports::service::{CuratedFile, CuratorId, EpisodeNumbers};

/// One play, placed on the title and the item it was of.
pub(super) struct Played {
    /// The kind of media it was.
    pub(super) kind: Kind,
    /// The catalogue reference of the film, or of the series the episode is of.
    pub(super) reference: i64,
    /// The episode it was; none for a film.
    pub(super) episode: Option<EpisodeNumbers>,
    /// When it was last heard.
    pub(super) heard: Instant,
    /// The account it played under.
    pub(super) account: Option<String>,
    /// Whether it was finished.
    pub(super) finished: bool,
}

/// One play the media server did not say the title of when it played, by the name it was
/// played under.
pub(super) struct Unplaced {
    /// The kind of media it was.
    pub(super) kind: Kind,
    /// The film's name, or the series' name for an episode.
    pub(super) name: String,
    /// When it was last heard.
    pub(super) heard: Instant,
}

/// One request a member made.
pub(super) struct Asked {
    /// The kind of media it asked for.
    pub(super) kind: Option<Kind>,
    /// The curator's id of the title it asked for, once a curator holds it.
    pub(super) item: Option<CuratorId>,
    /// The account the member who asked plays under.
    pub(super) member: Option<String>,
    /// When it was made.
    pub(super) made: Option<Instant>,
    /// Whether it is still open.
    pub(super) open: bool,
}

/// One title a curator holds, with the files it holds of it.
pub(super) struct Held {
    /// The curator, by its service id.
    pub(super) curator: String,
    /// The kind of media it is.
    pub(super) kind: Kind,
    /// The curator's id for it.
    pub(super) id: CuratorId,
    /// What it is called, as the curator holds it.
    pub(super) title: String,
    /// Its catalogue reference.
    pub(super) reference: i64,
    /// Each file the curator holds of it.
    pub(super) files: Vec<CuratedFile>,
}

/// What every title is weighed against.
pub(super) struct Weighed<'a> {
    /// Now.
    pub(super) now: Instant,
    /// How many seconds without a play keep an item from being a candidate.
    pub(super) idle: u64,
    /// Every play placed on its title.
    pub(super) played: &'a [Played],
    /// Every play whose title the media server did not say.
    pub(super) unplaced: &'a [Unplaced],
    /// Every request.
    pub(super) asked: &'a [Asked],
}

impl Weighed<'_> {
    /// Whether `at` is within the idle days.
    fn recent(&self, at: Instant) -> bool {
        self.now.seconds().saturating_sub(at.seconds()) < self.idle
    }
}

/// Each title holding a candidate, with its candidates, in the order the plan holds them.
pub(super) fn chosen(weighed: &Weighed<'_>, held: &[Held]) -> Vec<CleanupTitle> {
    let mut titles: Vec<CleanupTitle> = held
        .iter()
        .filter_map(|title| weighed_title(weighed, title))
        .collect();
    titles.sort_by(|one, other| {
        (&one.curator, one.kind, &one.id).cmp(&(&other.curator, other.kind, &other.id))
    });
    titles
}

/// `title` with its candidates, where it holds any.
fn weighed_title(weighed: &Weighed<'_>, title: &Held) -> Option<CleanupTitle> {
    let unplaced = weighed.unplaced.iter().any(|play| {
        play.kind == title.kind
            && weighed.recent(play.heard)
            && called(&play.name) == called(&title.title)
    });
    let asked: Vec<&Asked> = weighed
        .asked
        .iter()
        .filter(|asked| asked.kind == Some(title.kind) && asked.item.as_ref() == Some(&title.id))
        .collect();
    if unplaced || asked.iter().any(|asked| asked.open) {
        return None;
    }
    let mut candidates: Vec<CleanupCandidate> = title
        .files
        .iter()
        .filter_map(|file| candidate(weighed, title, &asked, file))
        .collect();
    if candidates.is_empty() {
        return None;
    }
    candidates.sort_by(|one, other| one.file.id.cmp(&other.file.id));
    Some(CleanupTitle {
        curator: title.curator.clone(),
        kind: title.kind,
        id: title.id.clone(),
        title: title.title.clone(),
        candidates,
    })
}

/// `file` of `title` as a candidate, where it is one.
fn candidate(
    weighed: &Weighed<'_>,
    title: &Held,
    asked: &[&Asked],
    file: &CuratedFile,
) -> Option<CleanupCandidate> {
    let mut episodes = file.episodes.clone();
    episodes.sort_unstable();
    episodes.dedup();
    let items: Vec<Option<EpisodeNumbers>> = match title.kind {
        Kind::Movies => vec![None],
        Kind::Tv if episodes.is_empty() => return None,
        Kind::Tv => episodes.iter().copied().map(Some).collect(),
    };
    let of = |item: Option<EpisodeNumbers>| {
        weighed.played.iter().filter(move |play| {
            play.kind == title.kind && play.reference == title.reference && play.episode == item
        })
    };
    if items.iter().any(|item| of(*item).next().is_none()) {
        return None;
    }
    let plays: Vec<&Played> = items.iter().flat_map(|item| of(*item)).collect();
    let last_played = plays.iter().map(|play| play.heard).max()?;
    if weighed.recent(last_played) {
        return None;
    }
    if asked
        .iter()
        .any(|asked| unfinished(weighed, asked, &items, &plays))
    {
        return None;
    }
    Some(CleanupCandidate {
        episodes,
        file: CleanupFile {
            id: file.id.clone(),
            path: file.path.clone(),
            size: file.size,
        },
        rule: CleanupRule::PlayedAndIdle,
        evidence: CleanupEvidence {
            last_played,
            finished: u64::try_from(plays.iter().filter(|play| play.finished).count())
                .unwrap_or(u64::MAX),
        },
    })
}

/// Whether the member who made `asked` has left `items` unfinished within the idle days:
/// they have not finished each of them, and they asked or last played any of them within
/// the idle days, or when cannot be told.
fn unfinished(
    weighed: &Weighed<'_>,
    asked: &Asked,
    items: &[Option<EpisodeNumbers>],
    plays: &[&Played],
) -> bool {
    let theirs: Vec<&&Played> = plays
        .iter()
        .filter(|play| asked.member.is_some() && play.account == asked.member)
        .collect();
    let finished = asked.member.is_some()
        && items.iter().all(|item| {
            theirs
                .iter()
                .any(|play| play.episode == *item && play.finished)
        });
    if finished {
        return false;
    }
    let engaged = theirs.iter().map(|play| play.heard).chain(asked.made).max();
    engaged.is_none_or(|at| weighed.recent(at))
}
