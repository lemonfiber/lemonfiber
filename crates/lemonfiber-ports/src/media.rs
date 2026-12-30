//! What kind of thing lemonfiber is handling — the words the boundary needs to name it.
//!
//! Which kind of video or title an item is, and how good an operator wants their music.
//! Each is a choice made well above this, and each has to cross the boundary: a port that
//! could not say which service it is asking about, or what quality to apply, would push
//! the naming into every caller.
//!
//! The definitions live here and are re-exported by the modules that own the *decisions* —
//! a port cannot reach up into the layer it serves, and the layer above is free to keep
//! calling them by their old names.

use lemonfiber_words::bytes::span;
use serde::{Deserialize, Serialize};

pub mod preset;

/// The two kinds of video a household files by resolution.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "MediaKind")]
pub enum Kind {
    /// Television: series, seasons and episodes.
    Tv,
    /// Film.
    Movies,
}

/// Every media type a service files, in the stack manifest's vocabulary.
pub use lemonfiber_manifest::container::MEDIA;

/// The media type a service declares for music.
pub const MUSIC: &str = "music";

/// The media type a service declares for books.
pub const BOOKS: &str = "books";

/// The media type a service declares for comics.
pub const COMICS: &str = "comics";

/// The media type a service declares for audiobooks.
pub const AUDIOBOOKS: &str = "audiobooks";

/// The media type a service declares for podcasts.
pub const PODCASTS: &str = "podcasts";

/// `words` as one choice is offered from them: `a, b, or c`.
#[must_use]
pub fn offered<T: AsRef<str>>(words: &[T]) -> String {
    match words {
        [] => String::new(),
        [only] => only.as_ref().to_owned(),
        [first, second] => format!("{} or {}", first.as_ref(), second.as_ref()),
        [rest @ .., last] => format!(
            "{}, or {}",
            rest.iter()
                .map(AsRef::as_ref)
                .collect::<Vec<_>>()
                .join(", "),
            last.as_ref()
        ),
    }
}

/// Every media type a quality choice may be made for: each kind of video, then music.
#[must_use]
pub fn chosen_for() -> Vec<&'static str> {
    Kind::ALL
        .into_iter()
        .map(Kind::media_type)
        .chain(std::iter::once(MUSIC))
        .collect()
}

impl Kind {
    /// Both, television first.
    pub const ALL: [Self; 2] = [Self::Tv, Self::Movies];

    /// The media type a service declares for this kind, and a selection draws its preset
    /// by, so a per-type choice reaches the right curator.
    #[must_use]
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::Tv => "tv",
            Self::Movies => "movies",
        }
    }

    /// The kind a media type names, or nothing where it names neither.
    #[must_use]
    pub fn for_media_type(media_type: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.media_type() == media_type)
    }

    /// The kind of video a service files, read from the media types it declares, or
    /// `None` for a service that files no video.
    ///
    /// Television before film whatever order they are declared in: a service filing
    /// both is filed as one, and which one has to be the same every run.
    #[must_use]
    pub fn of_declared(media_types: &[String]) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| {
            media_types
                .iter()
                .any(|media| media.as_str() == kind.media_type())
        })
    }

    /// The plain word for what is filed, as a household would say it — the noun a
    /// request is named by where its title could not be found.
    #[must_use]
    pub const fn noun(self) -> &'static str {
        match self {
            Self::Tv => "series",
            Self::Movies => "film",
        }
    }
}

/// What kind of title a curator files, a member asks for and a media server holds: a
/// series, a film, music, books, a comic, an audiobook or a podcast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum TitleKind {
    /// A series.
    Tv,
    /// A film.
    Movies,
    /// An album, or a whole artist asked for.
    Music,
    /// A book, or a whole author or series of books asked for.
    Books,
    /// A comic, or a whole series of comics.
    Comics,
    /// An audiobook.
    Audiobooks,
    /// A podcast.
    Podcasts,
}

impl TitleKind {
    /// Every kind, the kinds of video first.
    pub const ALL: [Self; 7] = [
        Self::Tv,
        Self::Movies,
        Self::Music,
        Self::Books,
        Self::Comics,
        Self::Audiobooks,
        Self::Podcasts,
    ];

    /// Every kind a curator files, the kinds of video first.
    pub const CURATED: [Self; 4] = [Self::Tv, Self::Movies, Self::Music, Self::Books];

    /// The media type a service declares for this kind.
    #[must_use]
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::Tv => Kind::Tv.media_type(),
            Self::Movies => Kind::Movies.media_type(),
            Self::Music => MUSIC,
            Self::Books => BOOKS,
            Self::Comics => COMICS,
            Self::Audiobooks => AUDIOBOOKS,
            Self::Podcasts => PODCASTS,
        }
    }

    /// The plain word for one item of it, as a curator files it.
    #[must_use]
    pub const fn noun(self) -> &'static str {
        match self {
            Self::Tv => Kind::Tv.noun(),
            Self::Movies => Kind::Movies.noun(),
            Self::Music => "album",
            Self::Books => "book",
            Self::Comics => "comic",
            Self::Audiobooks => "audiobook",
            Self::Podcasts => "podcast",
        }
    }

    /// What a household calls a title of this kind, one of them, as a search names what
    /// it looked among.
    #[must_use]
    pub const fn asked_noun(self) -> &'static str {
        match self {
            Self::Music => "album and artist",
            Self::Books => "book, author and series",
            Self::Tv | Self::Movies | Self::Comics | Self::Audiobooks | Self::Podcasts => {
                self.noun()
            }
        }
    }

    /// The kind of video it is, or `None` for every other kind.
    #[must_use]
    pub const fn video(self) -> Option<Kind> {
        match self {
            Self::Tv => Some(Kind::Tv),
            Self::Movies => Some(Kind::Movies),
            Self::Music | Self::Books | Self::Comics | Self::Audiobooks | Self::Podcasts => None,
        }
    }

    /// The kind a curator files, read from the media types it declares, or `None` for a
    /// service that files none a curator files.
    ///
    /// In [`TitleKind::CURATED`]'s order whatever order they are declared in, so a service
    /// declaring more than one is filed as the same one every run.
    #[must_use]
    pub fn of_declared(media_types: &[String]) -> Option<Self> {
        Self::CURATED
            .into_iter()
            .find(|kind| kind.declared_in(media_types))
    }

    /// Every kind a service declares among `media_types`, in [`TitleKind::ALL`]'s order
    /// whatever order they are declared in.
    #[must_use]
    pub fn declared(media_types: &[String]) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|kind| kind.declared_in(media_types))
            .collect()
    }

    /// Whether `media_types` names this kind's media type.
    fn declared_in(self, media_types: &[String]) -> bool {
        media_types
            .iter()
            .any(|media| media.as_str() == self.media_type())
    }
}

impl From<Kind> for TitleKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Tv => Self::Tv,
            Kind::Movies => Self::Movies,
        }
    }
}

/// How good the operator wants their music to sound, and how much disk they will
/// spend on it — chosen as a format preference, since music has no resolution to
/// choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Format {
    /// Small lossy files that sound great on phones, earbuds, and in the car:
    /// MP3/AAC at 320 kbps.
    Compact,
    /// A perfect copy of the CD, every bit kept: lossless FLAC or ALAC. The one
    /// chosen when the operator expresses no preference — the reason to keep a
    /// music library rather than stream it.
    Lossless,
    /// Studio-master quality where it exists, for a good hi-fi: 24-bit lossless.
    HiRes,
}

/// What choosing a format practically costs: the format it targets, roughly how much
/// disk an hour of it takes, and what to know about playing or finding it — the
/// three things the choice actually decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consequence {
    /// The audio format the choice targets, in plain terms.
    pub format: &'static str,
    /// Roughly how much disk an hour of music at this format takes.
    pub size_per_hour: String,
    /// What to know about playing it or finding it — the practical caveat beyond
    /// size, since a format the operator's devices cannot play, or that no release
    /// carries, is a cost too.
    pub note: &'static str,
}

impl Format {
    /// Every format, in the order they are offered — least to most demanding.
    pub const ALL: [Self; 3] = [Self::Compact, Self::Lossless, Self::HiRes];

    /// The format chosen when the operator expresses no preference: a lossless copy
    /// of the CD, the reason to keep a library rather than stream it.
    #[must_use]
    pub const fn default_format() -> Self {
        Self::Lossless
    }

    /// The plain-language name an operator selects the format by, and that it is
    /// stored under.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Lossless => "lossless",
            Self::HiRes => "hi-res",
        }
    }

    /// The format an operator named, or `None` where the name is not one of the three
    /// — so a mistyped choice is refused rather than guessed.
    #[must_use]
    pub fn from_label(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.label() == name)
    }

    /// What the format means, in the operator's terms rather than the tool's.
    #[must_use]
    pub const fn means(self) -> &'static str {
        match self {
            Self::Compact => "Small files that sound great on phones and in the car.",
            Self::Lossless => "A perfect copy of the CD — every bit of the recording kept.",
            Self::HiRes => "Studio-master quality where it exists, for a good hi-fi.",
        }
    }

    /// What the format practically costs — the format targeted, size per hour, and the
    /// caveat worth knowing — so the choice is made knowing its consequence.
    #[must_use]
    pub fn consequence(self) -> Consequence {
        let (format, note) = match self {
            Self::Compact => (
                "MP3 or AAC at 320 kbps",
                "plays on anything and streams easily over a slow connection",
            ),
            Self::Lossless => (
                "FLAC or ALAC, CD quality (16-bit)",
                "identical to the CD; a remote device may transcode it to stream",
            ),
            Self::HiRes => (
                "FLAC 24-bit, the studio master where it exists",
                "audiophile quality, but often unavailable and several times the size",
            ),
        };
        let (least, most) = self.range_per_hour();
        Consequence {
            format,
            size_per_hour: format!("about {} per hour", span(least, most)),
            note,
        }
    }

    /// The fewest and the most bytes an hour of music at this format roughly takes.
    #[must_use]
    pub const fn range_per_hour(self) -> (u64, u64) {
        match self {
            Self::Compact => (130_000_000, 150_000_000),
            Self::Lossless => (300_000_000, 600_000_000),
            Self::HiRes => (1_500_000_000, 2_500_000_000),
        }
    }

    /// Roughly how many bytes an hour of music at this format takes: the midpoint of
    /// [`Self::range_per_hour`].
    #[must_use]
    pub const fn bytes_per_hour(self) -> u64 {
        let (least, most) = self.range_per_hour();
        u64::midpoint(least, most)
    }
}

#[cfg(test)]
mod tests;
