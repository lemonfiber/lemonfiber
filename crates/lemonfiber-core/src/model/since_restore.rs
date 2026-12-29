//! What a restore put back that has not been healthy since, and the backup made first that is kept
//! until it is.

use serde::Serialize;

use crate::instant::Instant;

/// What a look at the services came to for what the last restores put back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SinceRestore {
    /// Each backup made first, by its path, that counts as an ordinary one again: everything that
    /// restore put back has been healthy.
    pub ordinary_again: Vec<String>,
    /// Each restore some of whose services have not been healthy since.
    pub awaiting: Vec<AwaitedRestore>,
}

/// One restore some of whose services have not been healthy since.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct AwaitedRestore {
    /// When it was.
    pub restored_at: Instant,
    /// Each service it put back that has not been healthy since.
    pub services: Vec<String>,
    /// The backup made first, kept until they have been healthy. Absent where the restore went on
    /// without one, so nothing leads back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_first: Option<KeptFirst>,
}

impl AwaitedRestore {
    /// What was restored and when, and what leads back, in one line.
    #[must_use]
    pub fn said(&self) -> String {
        let back = match &self.kept_first {
            Some(kept) => format!(
                "The backup made just before it, {} ({}), goes back with {}. It is kept \
                 until they have been healthy, and you may delete it",
                kept.path,
                lemonfiber_words::bytes::humanize(kept.bytes),
                kept.puts_back
            ),
            None => "No backup made just before it is there, so nothing leads back".to_owned(),
        };
        format!(
            "Restored on {} and not healthy since: {}. {back}",
            self.restored_at,
            self.services.join(", ")
        )
    }
}

/// A backup made of what a restore replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "BackupKeptFirst")]
pub struct KeptFirst {
    /// Where it is.
    pub path: String,
    /// How large it is, in bytes.
    pub bytes: u64,
    /// Whether it is kept when older backups are pruned, until what was restored has been healthy.
    /// Otherwise an earlier one still is, which holds the last state anybody saw working, or
    /// nothing was restored that can be healthy.
    pub is_protected: bool,
    /// The command that puts it back, ready to type.
    pub puts_back: String,
}

/// The backup a restore makes first, said before it begins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RestoreKeepsFirst")]
pub struct KeepsFirst {
    /// The bytes it takes, about.
    pub bytes: u64,
    /// The backup, by its path, that stays the protected one, where that is one made before an
    /// earlier restore. Absent where it is this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protects: Option<String>,
}

/// Why no backup can be made of what a restore replaces, and what that loses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RestoreUnbacked")]
pub struct Unbacked {
    /// Why it cannot be made.
    pub why: String,
    /// What the restore replaces for good without it.
    pub loses: Vec<String>,
    /// What this reading names itself: given back as `without_backup`, the restore goes on
    /// without a backup for this reason and this loss alone.
    pub agreement: String,
}
