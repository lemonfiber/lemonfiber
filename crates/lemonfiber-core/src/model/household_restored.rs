//! What a restore of the household's accounts came to for the people in them.

use serde::{Deserialize, Serialize};

use crate::app::putting_back::Noted;
use crate::instant::Instant;

/// Who was kept out of the accounts a restore brought back, and what could not be told.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct HouseholdRestored {
    /// Each account that was kept out before anybody could reach the media server.
    pub kept_out: Vec<KeptOut>,
    /// Each who is in the household now and not in what came back, by name: they need a new
    /// invitation.
    pub invite_again: Vec<String>,
    /// Each account that administered the media server when the backup was made and has had that
    /// role taken away since: it does not come back with it.
    pub role_ended: Vec<RoleEnded>,
    /// Why who left the household could not be told, or not wholly, where it could not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub household_untold: Option<String>,
    /// What is said of each account that was kept out, or that stays though the backup or the
    /// media server says otherwise.
    pub household_noted: Vec<Noted>,
    /// Each account whose password of today does not open it any more, by name: they changed it
    /// since the backup was made, and the one they had then opens it again. The media server may
    /// not remember every change.
    pub older_password: Vec<String>,
    /// Why there may be more of them, or why none can be named, where either is so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub older_password_untold: Option<String>,
    /// Each account that comes back switched on, those that administer the media server first,
    /// where who left the household could not be told, or the media server's plugin cannot tell
    /// whether an account of `kept_out` has a password. The media server stays stopped until the
    /// operator has said yes to them, and before that one is kept out by name.
    pub household_back: Vec<ComesBack>,
    /// Why the media server and what leads the household to it stay stopped, with what goes on,
    /// where they do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub household_shut: Option<HouseholdShut>,
}

/// One account that does not come back with the role of administrator it had in a backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RestoreRoleEnded")]
pub struct RoleEnded {
    /// Whose it is.
    pub name: String,
    /// Whether it is kept out as well, and named among those that are, rather than a member's
    /// that is switched on.
    pub kept_out: bool,
}

/// One account that comes back switched on with a restore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RestoreComesBack")]
pub struct ComesBack {
    /// Whose it is.
    pub name: String,
    /// Whether it administers the media server.
    pub administers: bool,
    /// Whether it can be kept out before the yes: not the account lemonfiber signs in
    /// with, and not the only one left that administers the media server.
    pub may_keep_out: bool,
}

/// Why the media server stays stopped after a restore, and what goes on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct HouseholdShut {
    /// Why.
    pub why: String,
    /// What the operator does to go on.
    pub remedy: String,
    /// Each account that could not be kept out.
    pub stuck: Vec<StuckIn>,
}

/// One account a restore could not keep out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RestoreStuckIn")]
pub struct StuckIn {
    /// Whose it is.
    pub name: String,
    /// Why it could not be.
    pub why: String,
}

/// What an operator chooses for the accounts a restore brought back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "RestoreChoice")]
pub enum Choice {
    /// Keep somebody out before the media server starts.
    KeepOut,
    /// Say yes to everybody who comes back, as they are named.
    Agree,
}

impl Choice {
    /// The words of the command line that choose it.
    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            Self::KeepOut => "household keep-out",
            Self::Agree => "household agree",
        }
    }
}

/// A choice for the accounts a restore brought back. Until its offer is answered it only says
/// what follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choosing {
    /// What is chosen.
    pub choice: Choice,
    /// Whose account, where it is about one.
    pub name: Option<String>,
    /// The offer being answered, as the reading that made it printed it.
    pub agreement: Option<String>,
}

/// What choosing for the accounts a restore brought back comes to, or came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct HouseholdChoice {
    /// Whether this run only said what it would do.
    pub rehearsed: bool,
    /// Whose account it is, where it is about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Everybody the yes is about, where it is one to who comes back.
    pub names: Vec<ComesBack>,
    /// Each account of the backup that is kept out, read beside those of `names`.
    pub kept_out: Vec<KeptOut>,
    /// Each account of the backup that comes back without the role of administrator it had.
    pub role_ended: Vec<RoleEnded>,
    /// What is chosen.
    pub choice: Choice,
    /// Whether that is done. Until its offer is answered nothing is.
    pub done: bool,
    /// What follows from it.
    pub said: String,
    /// The offer that is answered to go ahead.
    pub offer: String,
    /// The command that goes on after it.
    pub next: String,
}

/// One account a restore kept out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RestoreKeptOut")]
pub struct KeptOut {
    /// Whose it is.
    pub name: String,
    /// What was done with it.
    pub how: KeptOutHow,
    /// The command that gives them a new way in, where one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again: Option<String>,
    /// Why it is switched off, where that is not that its holder left: it could not be told
    /// whether it has a password, or it could not be made a member's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// What a restore did with an account it kept out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "RestoreKeptOutHow")]
pub enum KeptOutHow {
    /// It was removed again, as lemonfiber had removed it since the backup.
    Removed,
    /// It was switched off, with everything in it.
    SwitchedOff,
}

/// What the last restore of the household's accounts came to, for as long as somebody named in
/// it is not back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct HouseholdAfterRestore {
    /// When it was.
    pub at: Instant,
    /// Each account it kept out that is still out.
    pub kept_out: Vec<KeptOut>,
    /// Each who was in the household before it and has not been invited again, by name.
    pub invite_again: Vec<String>,
    /// Each account that administered the media server when the backup was made and came back
    /// without that role, for as long as something else of the restore still stands.
    pub role_ended: Vec<RoleEnded>,
    /// What could not be told of who left the household.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub untold: Option<String>,
    /// Each account whose password of before the restore does not open it any more, by name, for
    /// as long as they have not chosen another since.
    pub older_password: Vec<String>,
    /// Why there may be more of them, or why none can be named, where either is so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub older_password_untold: Option<String>,
    /// Each account that comes back switched on, for as long as the media server waits for the
    /// operator's yes to them.
    pub back: Vec<ComesBack>,
    /// Each account that could not be kept out, for which the media server stays stopped.
    pub stuck: Vec<StuckIn>,
}

impl HouseholdAfterRestore {
    /// Whether nothing of it stands any more.
    pub(crate) fn is_over(&self) -> bool {
        let nobody = self.kept_out.is_empty()
            && self.invite_again.is_empty()
            && self.older_password.is_empty();
        let nobody = nobody && self.back.is_empty() && self.stuck.is_empty();
        nobody && self.untold.is_none() && self.older_password_untold.is_none()
    }
}

/// How a restore will tell who left the household since the backup was made, said before it
/// begins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct HouseholdForetold {
    /// What tells it.
    pub kept_out: HouseholdToldBy,
    /// Each member lemonfiber removed since the backup was made, by name: they are removed
    /// again.
    pub noted: Vec<String>,
    /// Why the media server is not asked, where it is not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// What may keep the media server stopped afterwards, where its data comes back without the
    /// passwords of that day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub administrator: Option<String>,
    /// That whether an account has a password cannot be told, and what comes of it, where the
    /// media server's plugin offers no way to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub untried: Option<String>,
}

/// What tells a restore who left the household.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum HouseholdToldBy {
    /// The media server, asked before anything is replaced: whoever is not in it stays out.
    Asked,
    /// What lemonfiber noted alone: only whom it removed itself stays out.
    Noted,
    /// Nothing that reaches back to the backup: only whom lemonfiber removed since it began to
    /// note that stays out.
    Untold,
}
