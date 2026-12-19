//! A health the engine answers by running a command inside the service's container, and
//! the rules that command is held to.

use serde::{Deserialize, Serialize};

use super::started;

/// The field a service declares its health in.
pub(super) const FIELD: &str = "health";

/// How often, in seconds, the engine runs the command.
pub const INTERVAL_S: u32 = 2;

/// How long, in seconds, one run of the command is given.
pub const RUN_S: u32 = 5;

/// How many runs failing in a row, once its start period is over, make it unhealthy.
pub const RETRIES: u32 = 3;

/// Its start period, in seconds, where its health names no `timeout_s`.
pub const START_S: u32 = 60;

/// A service's health, as the rules and the record read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checking<'a> {
    /// Whether its kind is `command`.
    pub commanded: bool,
    /// The path it names.
    pub path: Option<&'a str>,
    /// The command it names.
    pub command: Option<&'a [String]>,
    /// How long, in seconds, it is waited on.
    pub timeout_s: Option<u32>,
}

/// The command the engine runs inside a service's container to say it is up, and how
/// long a failing run does not count against it once it starts.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceChecked")]
pub struct Checked {
    /// The program inside its image, then each argument, each a literal.
    pub command: Vec<String>,
    /// How long, in seconds, a failing run does not count against it once it starts.
    pub start_s: u32,
}

impl Checking<'_> {
    /// The command it is checked by, where its kind is `command` and it names one.
    #[must_use]
    pub fn checked(&self) -> Option<Checked> {
        let command = self
            .command
            .filter(|command| self.commanded && !command.is_empty())?;
        Some(Checked {
            command: command.to_vec(),
            start_s: self.timeout_s.unwrap_or(START_S),
        })
    }

    /// Each rule it breaks, as the part of it named, where one is, and what.
    pub(super) fn unfit(&self) -> Vec<(String, String)> {
        let mut found = Vec::new();
        let command = format!("{FIELD}.command");
        match (self.commanded, self.command) {
            (true, None) => found.push((
                FIELD.to_owned(),
                "is a command health naming no command; it takes command = [\"<program>\", \
                 \"<argument>\", …]"
                    .to_owned(),
            )),
            (true, Some([])) => found.push((
                command,
                "holds no entries; a command health runs a program inside the container".to_owned(),
            )),
            (true, Some(entries)) => {
                if entries.len() > started::MOST_ARGS {
                    found.push((
                        command.clone(),
                        format!(
                            "holds {} entries, and a command health runs at most {}",
                            entries.len(),
                            started::MOST_ARGS
                        ),
                    ));
                }
                for (at, entry) in entries.iter().enumerate() {
                    if let Some(why) = started::unfit(entry) {
                        found.push((format!("{command}[{at}]"), format!("{entry:?} {why}")));
                    }
                }
            }
            (false, Some(_)) => found.push((
                command,
                "is a command health's, and only kind = \"command\" runs one".to_owned(),
            )),
            (false, None) => {}
        }
        if self.commanded && self.path.is_some() {
            found.push((
                format!("{FIELD}.path"),
                "is an http health's path, and a command health asks no path".to_owned(),
            ));
        }
        found
    }
}

#[cfg(test)]
mod tests;
