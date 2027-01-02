//! The services a subtitle finder watches for something to subtitle.
//!
//! It does not discover them. Until it is told, it runs with nothing to do — the
//! household gets subtitles for nothing, which looks exactly like a household whose
//! releases happen not to have any.

use super::{EpisodeNumbers, Failure};
use crate::instant::Instant;
use crate::media::Kind;
use async_trait::async_trait;

/// A curator, as a subtitle finder needs to be told about it.
///
/// The host is a name on the stack's own network rather than an address: the finder
/// is a container beside them, so `127.0.0.1` there is the finder itself.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Watched {
    /// What it files, selecting the settings it is filed under. Only video carries
    /// subtitles, so only a kind of video is ever watched.
    pub which: Kind,
    /// The host the finder reaches it on.
    pub host: String,
    /// The port it listens on.
    pub port: u16,
    /// The curator's own key, which is what lets the finder read what it has.
    pub api_key: String,
}

impl std::fmt::Debug for Watched {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Watched")
            .field("which", &self.which)
            .field("host", &self.host)
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

/// What a subtitle finder already holds for one curator.
///
/// Read back so one already pointed at a curator is left alone rather than written
/// again, and so a write can be confirmed by reading it.
///
/// **The base path is not part of this**, deliberately: it is normalised on the way
/// in — `/` is stored as empty — so comparing it reports a difference nobody made.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Watching {
    /// Whether the finder is set to use this curator at all. Off is the default, and
    /// an address written with this left off is an address nothing reads.
    pub enabled: bool,
    /// The host it holds.
    pub host: String,
    /// The port it holds.
    pub port: u16,
    /// Whether it holds a key. The key itself is not read back for comparison — a
    /// credential is not something to carry around to decide whether to write one.
    pub keyed: bool,
}

/// A subtitle finder, told which curators to watch.
///
/// A port of its own rather than a method on the shared curator shape, because this is
/// the one service that is told about the others rather than being one of them —
/// the same reason the indexer's application sync is its own port.
#[async_trait]
pub trait Subtitles: Send + Sync {
    /// What the finder currently holds for `which`.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn watching(&self, which: Kind) -> Result<Watching, Failure>;

    /// Point the finder at a curator, and switch it on.
    ///
    /// Both at once, because either alone is nothing: an address the finder is not
    /// set to use is never read, and switching it on with no address gives it
    /// somewhere unreachable to look.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn watch(&self, watched: &Watched) -> Result<(), Failure>;
}

/// The household's language profile: the wanted languages as ISO 639-1 codes, in
/// preference order, none where the profile is unset.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct SubtitleLanguages {
    /// Each wanted language, most wanted first.
    pub codes: Vec<String>,
}

/// Where a provider a subtitle finder offers stands.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum SubtitleProviderState {
    /// It answers.
    Working,
    /// It turned the finder away for asking too often.
    RateLimited {
        /// When it may be asked again.
        until: Instant,
    },
    /// It cannot be reached.
    Unavailable {
        /// Why, in the finder's words.
        why: String,
    },
    /// It does not take the credential the finder holds for it.
    Refused {
        /// Why, in the finder's words.
        why: String,
    },
    /// The finder does not use it.
    Off,
}

/// One provider a subtitle finder offers.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct SubtitleProvider {
    /// Its name, as the finder names it.
    pub name: String,
    /// Whether it needs a paid tier.
    pub paid: bool,
    /// Whether it needs an account.
    pub account: bool,
    /// Where it stands.
    pub state: SubtitleProviderState,
}

/// The providers a subtitle finder is to use, by name; every other is switched off.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct ChosenProviders {
    /// Each provider to use.
    pub names: Vec<String>,
}

/// One title a curator files, named by the kind it files it as and the curator's own id
/// for it, and from minor 2 one episode of it by its season and number.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct SubtitledItem {
    /// The kind of video it is filed as.
    pub which: Kind,
    /// The curator's own id for it, as text from minor 3.
    #[schemars(with = "crate::service::TextFrom<{ crate::service::SUBTITLE_TEXT_IDS }>")]
    pub id: crate::service::CuratorId,
    /// The one episode of it meant, from minor 2; none for the whole title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = crate::service::since::<2>)]
    pub episode: Option<EpisodeNumbers>,
}

/// One subtitle a finder placed.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct SubtitlePlacement {
    /// Its language, as an ISO 639-1 code.
    pub language: String,
    /// The provider it came from.
    pub provider: String,
    /// The file beside the media it was placed in.
    pub file: String,
}

/// One subtitle a finder placed that is still as it placed it, with the item it was placed
/// for and when.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct StandingSubtitle {
    /// The item.
    pub item: SubtitledItem,
    /// The placement.
    pub placement: SubtitlePlacement,
    /// When the finder recorded placing it.
    pub at: Instant,
}

/// A wanted language a fetch found no subtitle in.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct UnfoundSubtitle {
    /// The language, as an ISO 639-1 code.
    pub language: String,
    /// Why none was placed, in the finder's words.
    pub why: String,
}

/// What one fetch came to.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct SubtitlesFetched {
    /// Each subtitle placed.
    pub placed: Vec<SubtitlePlacement>,
    /// Each wanted language none was found in.
    pub unfound: Vec<UnfoundSubtitle>,
}

/// One tracked item that lacks a wanted language.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct MissingSubtitles {
    /// The item.
    pub item: SubtitledItem,
    /// Each wanted language it lacks, as ISO 639-1 codes.
    pub languages: Vec<String>,
}

/// One placement flagged as wrong, for the item it was placed for.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct SubtitleFlag {
    /// The item.
    pub item: SubtitledItem,
    /// The placement.
    pub placement: SubtitlePlacement,
}

/// What flagging a placement came to.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum SubtitleFlagged {
    /// Another subtitle was placed in its language.
    Replaced {
        /// What was placed.
        placement: SubtitlePlacement,
    },
    /// None was placed in its place.
    Unreplaced {
        /// Why, in the finder's words.
        why: String,
    },
}

/// A subtitle finder, held to the household's languages and the providers it may use, and
/// asked what it fetches and placed.
#[async_trait]
pub trait Finding: Send + Sync {
    /// Hold the finder to seek exactly `languages`, in their order, and answer the
    /// languages it held before.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn languages(&self, languages: &SubtitleLanguages) -> Result<SubtitleLanguages, Failure>;

    /// The languages the finder seeks now, in their order, read without changing them.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn held_languages(&self) -> Result<SubtitleLanguages, Failure>;

    /// Each provider the finder offers.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn providers(&self) -> Result<Vec<SubtitleProvider>, Failure>;

    /// Use the providers `chosen` names and switch every other off.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when it is unreachable or refuses.
    async fn use_providers(&self, chosen: &ChosenProviders) -> Result<(), Failure>;

    /// Fetch `item`'s wanted languages now.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where the finder cannot, and [`Failure`] when it
    /// is unreachable or refuses.
    async fn fetch(&self, item: SubtitledItem) -> Result<SubtitlesFetched, Failure>;

    /// Each tracked item lacking a wanted language.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where the finder cannot say, and [`Failure`] when
    /// it is unreachable or refuses.
    async fn missing(&self) -> Result<Vec<MissingSubtitles>, Failure>;

    /// What the finder placed for `item`.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where the finder cannot say, and [`Failure`] when
    /// it is unreachable or refuses.
    async fn placed(&self, item: SubtitledItem) -> Result<Vec<SubtitlePlacement>, Failure>;

    /// Every subtitle the finder placed, for any item it holds, that is still as it placed
    /// it: one changed since is left out, and so is one it cannot tell of.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where the finder cannot say, and [`Failure`] when
    /// it is unreachable or refuses.
    async fn placements(&self) -> Result<Vec<StandingSubtitle>, Failure>;

    /// Remove the flagged placement, keep it from being placed again for its item, and
    /// fetch its language again.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where the finder cannot, and [`Failure`] when it
    /// is unreachable or refuses.
    async fn flag(&self, flag: &SubtitleFlag) -> Result<SubtitleFlagged, Failure>;

    /// Remove every subtitle placed for `item`.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where the finder cannot, and [`Failure`] when it
    /// is unreachable or refuses.
    async fn forget(&self, item: SubtitledItem) -> Result<(), Failure>;
}
