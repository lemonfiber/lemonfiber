//! What undoing an update of a plugin comes to, as the history, a rehearsal and the undo
//! itself say it.

use serde::Serialize;

use crate::instant::Instant;

/// An update of a plugin that can be undone, or was: the versions it goes between, and what
/// becomes of the data of each service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct UndoneUpdate {
    /// The plugin.
    pub plugin: String,
    /// The version it goes back from, with what it runs where `to` carries the same number.
    pub from: String,
    /// The version it goes back to, with what it runs where `from` carries the same number.
    pub to: String,
    /// Every service of the version it goes back to, in the order that version declares them.
    pub services: Vec<UndoneService>,
}

/// What undoing an update of a plugin does with what one of its services keeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct UndoneService {
    /// The service.
    pub service: String,
    /// The moment its data goes back to, just before the update. What it stored since is set
    /// aside, and comes back where the undo is undone. Null where its data stays as it is.
    pub goes_back_to: Option<Instant>,
    /// Whether the household's accounts go back with its data: each password, limit and
    /// account changed since the update.
    pub accounts: bool,
}

impl UndoneUpdate {
    /// What becomes of the data of each service, a line for each.
    #[must_use]
    pub fn said(&self) -> Vec<String> {
        self.services.iter().map(UndoneService::said).collect()
    }
}

impl UndoneService {
    /// What becomes of its data.
    fn said(&self) -> String {
        let Some(moment) = self.goes_back_to else {
            return format!("{}: its data stays as it is", self.service);
        };
        let accounts = if self.accounts {
            "; accounts, passwords and limits changed in it since go back too"
        } else {
            ""
        };
        format!(
            "{}: its data goes back to {}, just before the update, and what it stored since is \
             set aside until this is undone{accounts}",
            self.service,
            moment.said()
        )
    }
}
