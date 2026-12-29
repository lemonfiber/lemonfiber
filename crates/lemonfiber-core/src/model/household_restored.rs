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
    /// Why who left the household could not be told, or not wholly, where it could not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub household_untold: Option<String>,
    /// What is said of each account that was kept out, or that stays though the backup or the
    /// media server says otherwise.
    pub household_noted: Vec<Noted>,
    /// Why the media server and what leads the household to it stay stopped, with what goes on,
    /// where somebody could not be kept out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub household_shut: Option<String>,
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
    /// What could not be told of who left the household.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub untold: Option<String>,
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
