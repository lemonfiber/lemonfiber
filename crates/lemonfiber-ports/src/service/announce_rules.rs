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

/// The most grabs a filter makes inside its window.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct RuleCap {
    /// The grabs, one or more.
    #[schemars(range(min = 1))]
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
    /// The most characters one value of a list holds.
    pub const LONGEST_VALUE: usize = 100;

    /// The most values one list holds.
    pub const MOST_VALUES: usize = 50;

    /// Whether it holds a release to nothing, and so takes every release announced: a word
    /// or a title that any text matches, and no bytes at least, hold it to nothing.
    #[must_use]
    pub fn takes_everything(&self) -> bool {
        let open = |values: &[String]| values.is_empty() || values.iter().any(|one| any_text(one));
        let held = Self {
            words: Vec::new(),
            titles: Vec::new(),
            smallest: self.smallest.filter(|bytes| *bytes > 0),
            ..self.clone()
        };
        open(&self.words) && open(&self.titles) && held == Self::default()
    }
}

/// Whether `value` is matched by any text there is.
fn any_text(value: &str) -> bool {
    let value = value.trim();
    value.contains('*')
        && value.chars().all(|one| matches!(one, '*' | '?'))
        && value.chars().filter(|one| *one == '?').count() <= 1
}

/// The filter somebody made in the watcher's own screen that one lemonfiber keeps was made
/// from.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceOriginal {
    /// The watcher's own id for it.
    pub id: String,
    /// Its name when it was taken over.
    pub name: String,
    /// Whether it was on when it was taken over, which undoing the take-over puts back.
    pub was_on: bool,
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
    /// The filter it was made from, where it took one over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<AnnounceOriginal>,
}

impl AnnounceRule {
    /// The most characters its name holds.
    pub const LONGEST_NAME: usize = 100;
}

/// One filter lemonfiber keeps, as a watcher is handed it.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct HandedFilter {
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
    /// Its cap, which holds exactly.
    pub cap: RuleCap,
    /// What it wants of a release.
    pub wants: AnnounceWants,
    /// The order it is asked in, the highest first.
    pub priority: i32,
}

impl From<&AnnounceRule> for HandedFilter {
    fn from(rule: &AnnounceRule) -> Self {
        Self {
            id: rule.id.clone(),
            name: rule.name.clone(),
            enabled: rule.enabled,
            trackers: rule.trackers.clone(),
            destination: rule.destination.clone(),
            cap: rule.cap,
            wants: rule.wants.clone(),
            priority: rule.priority,
        }
    }
}

/// Every filter lemonfiber keeps, which a watcher holds of those it made and no other.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct HandedFilters {
    /// Whether it changes nothing, answering what it would change.
    pub dry_run: bool,
    /// Each filter.
    pub filters: Vec<HandedFilter>,
}

/// What handing a watcher one filter came to.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub enum FilterSettled {
    /// It held it as given.
    Unchanged,
    /// It held none, and made it.
    Made,
    /// It held it otherwise, and wrote it over.
    PutBack,
    /// It held one it made that is no longer given, and removed it.
    Removed,
    /// It holds it otherwise than given, or still holds one no longer given.
    Refused {
        /// Why, in the watcher's words.
        why: String,
    },
}

/// One filter a watcher was handed, or made before and was not given again.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct SettledFilter {
    /// The id lemonfiber gave it.
    pub id: String,
    /// What became of it.
    pub came_to: FilterSettled,
}

/// The one thing asked of a filter somebody made in the watcher's own screen: that it is on,
/// or off.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct OriginalSwitch {
    /// The watcher's own id for it.
    pub id: String,
    /// Whether it is to be on.
    pub enabled: bool,
    /// The id lemonfiber gave the filter made from it.
    pub made_into: String,
}

/// How a filter somebody made in the watcher's own screen stands.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct OriginalStanding {
    /// Whether the watcher holds it.
    pub there: bool,
    /// Whether it is on.
    pub enabled: bool,
}

/// What a watcher holds one of its filters as.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceFilterSet {
    /// The watcher's own id for it.
    pub id: String,
    /// The id lemonfiber gave it, where it was handed to the watcher; none where somebody made
    /// it in the watcher's own screen.
    pub made_as: Option<String>,
    /// Whether its cap holds exactly, rather than one a burst of matches can pass.
    pub exact: bool,
    /// Each tracker it is held against, as the watcher names it.
    pub trackers: Vec<String>,
    /// What it wants of a release, as far as there is a field for it.
    pub wants: AnnounceWants,
    /// The order it is asked in, the highest first.
    pub priority: i32,
    /// How many settings it holds that there is no field for.
    pub beyond: u32,
    /// What it is named as it stands by, another after every change of it.
    pub revision: String,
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
