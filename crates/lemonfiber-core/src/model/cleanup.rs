//! Library cleanup as the operator reads it: where it stands, its proof, the plan last
//! drawn and what the last apply came to, naming no member.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Proof;
use crate::instant::Instant;
use crate::ports::media::Kind;
use crate::ports::service::{CuratorId, EpisodeNumbers};

/// Where library cleanup stands, and what a cleanup command did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CleanupReport {
    /// Where it stands.
    pub state: CleanupState,
    /// Whether it is proved against the record of playback, the request service and the
    /// curators.
    pub proof: Proof,
    /// How many days without a play keep an item from being a candidate.
    pub idle_days: u32,
    /// Why the last plan asked for was refused, where it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    /// The plan last drawn and not yet applied; absent where none is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<CleanupPlan>,
    /// Whether the plan drawn last matched nothing, so there is nothing to confirm.
    pub nothing_matches: bool,
    /// What the last apply came to; absent where nothing was applied yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applied: Option<CleanupApplied>,
    /// Whether this was a rehearsal: a plan drawn is not kept and an apply removes nothing.
    pub rehearsed: bool,
}

/// Where library cleanup stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum CleanupState {
    /// No media server in this stack reports what is played, or no curator files video,
    /// so cleanup does not run.
    Unconfigured,
    /// No plan is waiting to be confirmed.
    Idle,
    /// A plan answered by a rehearsal, nothing removed.
    DryRun,
    /// A plan is drawn and waits for the operator to confirm it.
    AwaitingConfirmation,
    /// A confirmed plan is being applied.
    Cleaning,
    /// The record of playback, the request service or a curator could not be read, so no
    /// candidate is chosen.
    Degraded,
    /// The operator holds cleanup: plans are drawn, none applied.
    Held,
}

/// A cleanup plan: every candidate, by the title it is of, with the space each reclaims,
/// the rule that chose it and its evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CleanupPlan {
    /// The SHA-256 of its candidates with each one's files, sizes and evidence, in
    /// lower-case hexadecimal: what `cleanup-apply` takes.
    pub id: String,
    /// When it was drawn.
    pub drawn: Instant,
    /// How many bytes applying it reclaims.
    pub reclaims: u64,
    /// Each title a candidate is of, whole.
    pub titles: Vec<CleanupTitle>,
    /// Each title held back because a play of it may have been missed, by why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_back: Vec<CleanupHeldBack>,
    /// What the media server cannot tell of its titles, in the operator's words, where it was
    /// asked because a play may have been missed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<String>,
}

/// The titles a plan leaves out for one reason: a play of them may have been missed, and the
/// media server does not settle it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CleanupHeldBack {
    /// Why, in the operator's words.
    pub why: String,
    /// What each is called, as its curator holds it.
    pub titles: Vec<String>,
    /// The day from which a plan can hold them again.
    pub from: Instant,
}

/// One title the plan holds candidates of, each answered on its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CleanupTitle {
    /// The curator filing it, by its service id.
    pub curator: String,
    /// The kind of media it is.
    pub kind: Kind,
    /// The curator's id for it.
    pub id: CuratorId,
    /// What it is called, as the curator holds it.
    pub title: String,
    /// Each candidate of it, one file each.
    pub candidates: Vec<CleanupCandidate>,
}

/// One file a rule chose, with what it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CleanupCandidate {
    /// The episodes it holds by their season and number; none for a film.
    pub episodes: Vec<EpisodeNumbers>,
    /// The file.
    pub file: CleanupFile,
    /// The rule that chose it.
    pub rule: CleanupRule,
    /// What the household's playback says of it, naming nobody.
    pub evidence: CleanupEvidence,
}

/// One file a candidate removes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CleanupFile {
    /// The curator's id for it.
    pub id: CuratorId,
    /// Where it is, as the curator holds it.
    pub path: String,
    /// How large it is, in bytes.
    pub size: u64,
}

/// The rule that chose a candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum CleanupRule {
    /// Played at least once, nobody has played it within the idle days, no request for it
    /// is open and nobody who asked for it has left it unfinished within them.
    PlayedAndIdle,
}

/// What the household's playback says of a candidate, naming nobody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CleanupEvidence {
    /// When anybody last played it.
    pub last_played: Instant,
    /// How many plays of it were finished.
    pub finished: u64,
}

/// What the last apply came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CleanupApplied {
    /// The plan applied, by its id.
    pub plan: String,
    /// When it was applied.
    pub at: Instant,
    /// Each file it asked a curator to remove, and what that came to; none where the viewing
    /// history was deleted while it ran, the change journal naming each.
    pub files: Vec<CleanedFile>,
}

/// One file an apply asked a curator to remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CleanedFile {
    /// The curator filing it, by its service id.
    pub curator: String,
    /// The title it is of, as the curator holds it.
    pub title: String,
    /// Where it was, as the curator held it.
    pub path: String,
    /// What asking came to.
    pub came_to: Cleaned,
    /// Why it was kept; absent where it was not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// What asking a curator to remove one file came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Cleaned {
    /// It was removed.
    Removed,
    /// It was kept: the curator could not be asked, or refused.
    Kept,
    /// It was gone already, by other means.
    AlreadyGone,
}
