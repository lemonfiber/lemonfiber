//! How many streams Jellyfin plays and how much its library holds, counted from what it
//! answers its administrator. No word of an answer is kept: what is read holds numbers and
//! whether something plays, and an answer that could not be read leaves nothing of itself
//! behind, so no member, title, device or address reaches a page, a log or an error.

use std::sync::Arc;
use std::time::Duration;

use adapter_kit_jellyfin::playing::SESSIONS;
use lemonfiber_adapter_kit::exporting::{written, Counts};
use lemonfiber_ports::http::Method;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::Deserialize;
use tokio::sync::Mutex;
use tokio::time::Instant;

use super::Jellyfin;

const STREAMS: &str = "lemonfiber_jellyfin_streams";

const LIBRARY_ITEMS: &str = "lemonfiber_jellyfin_library_items";

/// Each series the page holds.
pub const SERIES: [&str; 2] = [STREAMS, LIBRARY_ITEMS];

const LIBRARY: &str = "/Items/Counts";

/// How long one count of the library stands, which Jellyfin makes with a query a kind.
const COUNTED_FOR: Duration = Duration::from_secs(15 * 60);

/// How long a library that could not be counted is left alone.
const UNCOUNTED_FOR: Duration = Duration::from_secs(5 * 60);

/// The most one count of the library may take, inside what a scrape is given.
const COUNTED_WITHIN: Duration = Duration::from_secs(5);

/// One session Jellyfin lists.
#[derive(Deserialize)]
struct Session {
    #[serde(rename = "NowPlayingItem", default)]
    playing: Option<IgnoredAny>,
    #[serde(rename = "PlayState", default)]
    state: State,
}

#[derive(Deserialize, Default)]
struct State {
    #[serde(rename = "PlayMethod", default)]
    method: Option<Played>,
}

/// How a stream reaches its player.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
enum Played {
    DirectPlay,
    DirectStream,
    Transcode,
    #[serde(other)]
    Unknown,
}

/// Each way a stream reaches its player, as the page names it.
const PLAYED: [(&str, Played); 4] = [
    ("direct_play", Played::DirectPlay),
    ("direct_stream", Played::DirectStream),
    ("transcode", Played::Transcode),
    ("unknown", Played::Unknown),
];

/// How many of each kind Jellyfin says its library holds.
#[derive(Deserialize)]
struct Library {
    #[serde(rename = "MovieCount")]
    movie: u64,
    #[serde(rename = "SeriesCount")]
    series: u64,
    #[serde(rename = "EpisodeCount")]
    episode: u64,
    #[serde(rename = "AlbumCount")]
    album: u64,
    #[serde(rename = "SongCount")]
    song: u64,
    #[serde(rename = "BookCount")]
    book: u64,
}

/// The page counted from one Jellyfin, with its library as last counted.
pub struct Metering {
    jellyfin: Arc<Jellyfin>,
    library: Mutex<Option<Counted>>,
}

/// The library as counted when it was asked for, or none where it could not be.
struct Counted {
    asked: Instant,
    library: Option<Counts>,
}

impl Counted {
    fn stands(&self) -> bool {
        let standing = if self.library.is_some() {
            COUNTED_FOR
        } else {
            UNCOUNTED_FOR
        };
        self.asked.elapsed() < standing
    }
}

impl Metering {
    /// The page counted from `jellyfin`, nothing counted yet.
    #[must_use]
    pub fn of(jellyfin: Arc<Jellyfin>) -> Self {
        Self {
            jellyfin,
            library: Mutex::new(None),
        }
    }

    /// The page as it stands now: none where Jellyfin does not say what it plays, and
    /// without the library where that could not be counted.
    pub async fn page(&self) -> Option<String> {
        let streams = self.jellyfin.streams().await?;
        let library = self.library().await;
        written(
            &[Some(streams), library]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>(),
        )
    }

    /// The library as last counted while that stands, and counted again otherwise.
    async fn library(&self) -> Option<Counts> {
        let mut held = self.library.lock().await;
        if let Some(counted) = held.as_ref().filter(|counted| counted.stands()) {
            return counted.library.clone();
        }
        let asked = Instant::now();
        let library = tokio::time::timeout(COUNTED_WITHIN, self.jellyfin.library())
            .await
            .ok()
            .flatten();
        *held = Some(Counted {
            asked,
            library: library.clone(),
        });
        library
    }
}

impl Jellyfin {
    /// What Jellyfin answers at `path`, read as a `T` that keeps none of its words, or none
    /// where it could not be read.
    async fn counted<T: DeserializeOwned>(&self, path: &str) -> Option<T> {
        let response = self.as_admin(Method::Get, path, None).await.ok()?;
        response
            .is_success()
            .then(|| serde_json::from_str(&response.body).ok())
            .flatten()
    }

    /// How many streams play now, by how each reaches its player.
    async fn streams(&self) -> Option<Counts> {
        let sessions: Vec<Session> = self.counted(SESSIONS).await?;
        let played: Vec<Played> = sessions
            .into_iter()
            .filter(|session| session.playing.is_some())
            .map(|session| session.state.method.unwrap_or(Played::Unknown))
            .collect();
        Some(Counts {
            name: STREAMS,
            help: "How many streams Jellyfin plays now, by how each reaches its player.",
            label: "method",
            samples: PLAYED
                .into_iter()
                .map(|(name, way)| (name, played.iter().map(|one| u64::from(*one == way)).sum()))
                .collect(),
        })
    }

    /// How many items of each kind the library holds.
    async fn library(&self) -> Option<Counts> {
        let library: Library = self.counted(LIBRARY).await?;
        Some(Counts {
            name: LIBRARY_ITEMS,
            help: "How many items Jellyfin's library holds, by kind.",
            label: "kind",
            samples: vec![
                ("film", library.movie),
                ("series", library.series),
                ("episode", library.episode),
                ("album", library.album),
                ("song", library.song),
                ("book", library.book),
            ],
        })
    }
}

#[cfg(test)]
mod tests;
