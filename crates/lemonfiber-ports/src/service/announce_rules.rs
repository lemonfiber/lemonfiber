//! The filters an announce watcher is handed: what each wants of a release, where it
//! delivers it, and the cap it holds to.
//!
//! None has a field for a program, a script, a web address or a setting of the watcher's
//! own, so a watcher whose filters can run a program cannot be made to through one.

/// What a cap counts its grabs over: the last hour, day or week.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum CapPer {
    /// The last hour.
    Hour,
    /// The last day.
    Day,
    /// The last week.
    Week,
}

impl CapPer {
    /// Every window a cap counts over.
    pub const ALL: [Self; 3] = [Self::Hour, Self::Day, Self::Week];

    /// The word it is written as.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Hour => "hour",
            Self::Day => "day",
            Self::Week => "week",
        }
    }

    /// The window `word` names, or none.
    #[must_use]
    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|per| per.word() == word)
    }
}

/// The most grabs a filter makes inside its window.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct RuleCap {
    /// The grabs, one or more.
    pub grabs: u32,
    /// What they are counted over.
    pub per: CapPer,
}

/// What a filter wants of a release; nothing wanted is everything taken.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(default, deny_unknown_fields)]
pub struct AnnounceWants {
    /// Words its name holds, any one of them, `*` and `?` standing for any text and any
    /// character.
    pub words: Vec<String>,
    /// Words its name does not hold.
    pub without: Vec<String>,
    /// Titles, any one of them.
    pub titles: Vec<String>,
    /// Years, any one of them.
    pub years: Vec<u16>,
    /// Resolutions, any one of them, as the watcher names them.
    pub resolutions: Vec<String>,
    /// Sources, any one of them, as the watcher names them.
    pub sources: Vec<String>,
    /// Codecs, any one of them, as the watcher names them.
    pub codecs: Vec<String>,
    /// Release groups, any one of them.
    pub groups: Vec<String>,
    /// Release groups it is not from.
    pub without_groups: Vec<String>,
    /// The fewest bytes it holds.
    pub smallest: Option<u64>,
    /// The most bytes it holds.
    pub largest: Option<u64>,
    /// Categories, any one of them, as the tracker names them.
    pub categories: Vec<String>,
    /// Whether it is taken only where it is freeleech.
    pub freeleech: bool,
}

impl AnnounceWants {
    /// Whether it wants nothing, and so takes every release announced.
    #[must_use]
    pub fn takes_everything(&self) -> bool {
        *self == Self::default()
    }
}

/// One filter lemonfiber keeps, whole.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceRule {
    /// The id lemonfiber gave it, which never changes.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Whether it is on.
    pub enabled: bool,
    /// Each tracker it is held against, one or more, as the watcher names it.
    pub trackers: Vec<String>,
    /// The one destination it delivers to, by the name the watcher was handed it by.
    pub destination: String,
    /// Its cap.
    pub cap: RuleCap,
    /// What it wants of a release.
    pub wants: AnnounceWants,
    /// The order it is asked in, the highest first.
    pub priority: i32,
}

/// A destination a filter can deliver to.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct ChoiceDestination {
    /// The name the watcher was handed it by.
    pub name: String,
    /// Whether it is a curator, which follows what it is sent, rather than a download
    /// client.
    pub curates: bool,
}

/// What a filter can be made of.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceChoices {
    /// Each tracker the watcher holds.
    pub trackers: Vec<String>,
    /// Each destination it was handed.
    pub destinations: Vec<ChoiceDestination>,
    /// Each resolution it knows.
    pub resolutions: Vec<String>,
    /// Each source it knows.
    pub sources: Vec<String>,
    /// Each codec it knows.
    pub codecs: Vec<String>,
}
