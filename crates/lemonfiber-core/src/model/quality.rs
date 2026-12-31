//! What the quality and music surfaces answer with.
//!
//! One of the report families the machine-readable contract is made of; they live in
//! separate files and are re-exported as one, so `crate::model::X` reads the same as it
//! always did.

use serde::{Deserialize, Serialize};

use super::{Disposition, Triggered};

/// One preset in force, and what it means for the media it applies to — the
/// operator's question answered in their own terms, with no scoring vocabulary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct PresetChoice {
    /// What this applies to: `everything`, or a specific media type.
    pub scope: String,
    /// The preset's plain-language name.
    pub preset: String,
    /// What it means, in the operator's terms rather than the tool's.
    pub means: String,
    /// The resolution and encode it targets.
    pub resolution: String,
    /// Roughly how much disk an hour of it takes.
    pub size_per_hour: String,
    /// What playback costs, in plain terms.
    pub transcoding: String,
    /// Whether this host would have to transcode it in software — the caution
    /// stated before a choice a household cannot smoothly play.
    pub needs_transcoding_here: bool,
}

/// One audio-format choice in force, for media that has no resolution — the same
/// question as a [`PresetChoice`], answered in format terms rather than resolution.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct MusicChoice {
    /// What this applies to — `music`.
    pub scope: String,
    /// The format's plain-language name.
    pub format: String,
    /// What it means, in the operator's terms.
    pub means: String,
    /// The audio format it targets, in plain terms.
    pub targets: String,
    /// Roughly how much disk an hour of it takes.
    pub size_per_hour: String,
    /// The practical caveat worth knowing — playing it, or finding it.
    pub note: String,
}

/// What a quality choice may be made from, each in the plain terms the command takes it in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct QualityOffered {
    /// Every resolution preset, least to most demanding.
    pub presets: Vec<String>,
    /// Every format music may take, least to most demanding.
    pub formats: Vec<String>,
    /// Every kind of media a choice may be made for apart from everything at once.
    pub media_types: Vec<String>,
}

/// The operator's quality choice, what each preset means, and what the command
/// did with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct QualityReport {
    /// The global choice first, then each media type set apart from it. While a choice is
    /// pending, the ones on record.
    pub choices: Vec<PresetChoice>,
    /// The choice asked for, apart from the ones on record. Only while it is pending.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<PresetChoice>,
    /// The audio-format choice for music, where one is set — media that has no
    /// resolution, so it is reported apart from the resolution presets rather than
    /// forced into their shape.
    pub music: Option<MusicChoice>,
    /// Whether the quality sync config has been hand-edited since lemonfiber wrote it —
    /// the `customised` state, in which the preset is no longer authoritative until
    /// it is deliberately re-asserted. For a reapply, whether an edit was overwritten.
    pub customised: bool,
    /// The hand-edited config a reapply replaced — or, rehearsed, would replace — with
    /// the diff of what goes against what lands in its place.
    ///
    /// Absent everywhere else, and absent for a reapply over a config already in
    /// lemonfiber's own hand. Consent given against a yes-or-no is consent to
    /// something the operator was never shown: they know a file they edited is about
    /// to go, and not which of their lines is in it. The lines are masked the way
    /// every stack-file diff is, so a key that drifted is named without its value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overwritten: Option<crate::model::StackEdit>,
    /// What became of the choice.
    pub disposition: Disposition,
    /// What agrees to the choice as it is reviewed here: sent back, it is the yes to that
    /// choice over the one on record, and to nothing else. Only while the choice is pending.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<String>,
    /// What a choice may be made from.
    pub offered: QualityOffered,
    /// For each curator a quality sync holds to the preset, where the sync stands with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sync: Vec<QualitySync>,
    /// What a choice changes, in the stack's words; present where this answers one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<String>,
    /// A release's score explained, where one was asked about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explained: Option<ScoreExplained>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
}

/// What choosing an audio format for music did: the choice, whether it was recorded
/// or only rehearsed, and — once recorded — what became of applying it to the music
/// service.
///
/// Music has no resolution and no community profile to lean on, so unlike a resolution
/// preset the choice is carried straight to the service through its API. The choice is
/// still recorded first, so it is remembered even when the service cannot be reached.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct MusicReport {
    /// The format chosen, what it means, and what it costs.
    pub choice: MusicChoice,
    /// The format on record it takes the place of, where one is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<MusicChoice>,
    /// Whether the choice was recorded, or only reviewed or rehearsed.
    pub disposition: Disposition,
    /// What agrees to the choice as it is reviewed here: sent back, it is the yes to that
    /// choice over the one on record, and to nothing else. Only while the choice is pending.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<String>,
    /// What became of applying it to the music service, or `None` for a rehearsal
    /// that applied nothing.
    pub outcome: Option<Triggered>,
    /// What the choice changes, in the stack's words.
    pub changes: String,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
}

/// Whether an automation works, in the one shape every automation's read carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Proof {
    /// What the proof came to.
    pub state: ProofState,
    /// When it last ran, in whole Unix seconds; absent where it never has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<u64>,
    /// What it ran against, named.
    pub against: String,
    /// Why it is not working, in the operator's words; absent where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// What a proof came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ProofState {
    /// It held against real data.
    Working,
    /// It has not held, or has not run.
    Unproven,
    /// It could not be told.
    Unknown,
}

/// Where a quality sync stands with one curator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SyncState {
    /// Nothing holds the curator to the preset, or it cannot be proved.
    Unconfigured,
    /// The read-back confirmed the curator holds what the catalogue gives the preset.
    InSync,
    /// The curator diverges from the preset, and a diff is there to apply.
    Drift,
    /// A rehearsal computed a diff that has not been applied.
    Previewed,
    /// lemonfiber wrote the preset and the sync has not run against the curator since.
    Waiting,
    /// The sync ran after lemonfiber wrote, and the read-back did not confirm it.
    Failed,
    /// The read-back could not read the curator: it did not answer, or refused.
    Unreached,
    /// The read-back diverged after one that confirmed it, with no write by lemonfiber
    /// between: something else writes the curator.
    Conflict,
    /// The catalogue could not be read, and the curator was left as it was.
    SourceUnavailable,
}

/// One score a diff changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ScoreChange {
    /// The quality profile, by name.
    pub profile: String,
    /// The custom format, by name.
    pub format: String,
    /// What the curator gives it now; absent where it gives it nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<i32>,
    /// What the catalogue gives it.
    pub to: i32,
}

/// Which of a quality profile's two limits a change is to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ProfileLimit {
    /// The least total a release must score to be taken.
    Minimum,
    /// The total past which nothing is upgraded.
    Cutoff,
}

/// One quality profile limit a diff changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct LimitChange {
    /// The quality profile, by name.
    pub profile: String,
    /// Which limit.
    pub limit: ProfileLimit,
    /// What the curator holds now.
    pub from: i32,
    /// What the catalogue gives.
    pub to: i32,
}

/// What reconciling one curator to the preset creates, changes and removes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SyncDiff {
    /// Each custom format to create, by name.
    pub formats_created: Vec<String>,
    /// Each quality profile to create, by name.
    pub profiles_created: Vec<String>,
    /// Each score to change.
    pub scores_changed: Vec<ScoreChange>,
    /// Each quality profile's minimum or cutoff score to change.
    #[serde(default)]
    pub limits_changed: Vec<LimitChange>,
    /// Each custom format the preset does not name that pruning removes, by name; empty
    /// while pruning is off.
    pub formats_removed: Vec<String>,
}

/// A quality sync's account of one curator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct QualitySync {
    /// The curator, by name.
    pub curator: String,
    /// What it files.
    pub media_type: String,
    /// Where the sync stands with it.
    pub state: SyncState,
    /// What reconciling it to the preset would do.
    pub diff: SyncDiff,
    /// Each way the curator differs from what the catalogue gives the preset, in the
    /// operator's words.
    pub differences: Vec<String>,
    /// Whether the sync is proved.
    pub proof: Proof,
    /// What a sync asked of lemonfiber did with it; absent where none was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applied: Option<SyncApplied>,
}

impl SyncDiff {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.formats_created.is_empty()
            && self.profiles_created.is_empty()
            && self.scores_changed.is_empty()
            && self.limits_changed.is_empty()
            && self.formats_removed.is_empty()
    }
}

/// What a sync asked of lemonfiber did with one curator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum SyncApplied {
    /// The diff was recorded in the journal and the preset written, each removal made;
    /// the sync takes the preset up when it next runs against the curator.
    Written,
    /// A rehearsal computed the diff and wrote nothing.
    Rehearsed,
    /// The curator already holds what the catalogue gives, so nothing was written.
    Unchanged,
    /// A hand edit to the sync's configuration stands, so nothing was written over it.
    Kept {
        /// The edited configuration, named as it may be shown.
        path: String,
    },
    /// Nothing was written, or not all of it.
    Refused {
        /// Why, in the operator's words.
        why: String,
    },
}

/// How a release's total stands against the profile it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ScoreStanding {
    /// Below the profile's minimum: the curator does not take it.
    BelowMinimum,
    /// At or past the minimum and short of the cutoff: taken, and upgraded past.
    Taken,
    /// At or past the cutoff: taken, and nothing upgrades it.
    AtCutoff,
    /// The curator parses it as nothing it holds, so no profile scores it.
    Unprofiled,
    /// The curator could not be asked.
    Unknown,
}

/// One custom format a release matches, and what the profile gives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct FormatContribution {
    /// The custom format, by name.
    pub format: String,
    /// What the profile gives it; zero where it gives it nothing.
    pub score: i32,
}

/// A release's score explained from the curator's own answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ScoreExplained {
    /// The release, by its title.
    pub release: String,
    /// What it was asked of.
    pub media_type: String,
    /// The curator that scored it; absent where none files that media type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curator: Option<String>,
    /// The quality profile that scores it, by name; absent where none does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Each custom format it matches.
    pub formats: Vec<FormatContribution>,
    /// What they come to.
    pub total: i32,
    /// The profile's minimum score; absent where no profile scores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum: Option<i32>,
    /// The profile's cutoff score; absent where no profile scores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutoff: Option<i32>,
    /// How the total stands against them.
    pub standing: ScoreStanding,
    /// Why it could not be explained, in the operator's words; absent where it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}
