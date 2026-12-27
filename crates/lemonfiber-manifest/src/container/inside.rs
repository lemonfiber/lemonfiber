//! What holds a service inside the stack, always or while a setting of its own is on, and
//! what a manifest naming such a setting is held to.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{undescribed, Constant, Container, Value, NAMESPACED};

/// Where a manifest says a service is held inside the stack.
pub const FIELD: &str = "network.internal";

/// The value of the setting that holds the service inside the stack.
pub const ON: &str = "on";

/// The value of the setting that lets the service go.
pub const OFF: &str = "off";

/// The key naming the setting.
const SETTING: &str = "setting";

/// The key saying what the setting is for.
const DESCRIPTION: &str = "description";

/// Every key a table deciding it by a setting holds, and the only ones.
const KEYS: [&str; 4] = [SETTING, DESCRIPTION, ON, OFF];

/// Whether a service is held inside the stack.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "ServiceInternal")]
pub enum Internal {
    /// Whatever the operator sets.
    Declared(bool),
    /// While a setting is on.
    Decided(Decided),
    /// A table that does not hold the keys naming a setting takes, which is refused.
    #[schemars(skip)]
    Unread(BTreeMap<String, Constant>),
}

/// A setting that holds a service inside the stack while it is on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceInternalSetting")]
pub struct Decided {
    /// The setting, one of the plugin's own.
    pub setting: String,
    /// What the setting is for, in the operator's words.
    pub description: String,
    /// What the service does while it is held inside the stack.
    pub on: String,
    /// What the service does while it is not.
    pub off: String,
}

impl Default for Internal {
    fn default() -> Self {
        Self::Declared(false)
    }
}

impl Internal {
    /// Whether the service is never held inside the stack, whatever is set.
    #[must_use]
    pub const fn never(&self) -> bool {
        matches!(self, Self::Declared(false))
    }

    /// Whether the service is always held inside the stack, whatever is set.
    #[must_use]
    pub const fn always(&self) -> bool {
        matches!(self, Self::Declared(true))
    }

    /// The setting that decides it, where one does.
    #[must_use]
    pub const fn decided(&self) -> Option<&Decided> {
        match self {
            Self::Decided(decided) => Some(decided),
            Self::Declared(_) | Self::Unread(_) => None,
        }
    }
}

impl Decided {
    /// Each text it says, beside the key it is under.
    const fn texts(&self) -> [(&'static str, &String); 3] {
        [
            (DESCRIPTION, &self.description),
            (ON, &self.on),
            (OFF, &self.off),
        ]
    }
}

impl Container<'_> {
    /// What is wrong with how `internal` names the setting that decides it: a key missing,
    /// unknown or holding no text, a setting outside its own namespace, or a text that is
    /// no description.
    pub(super) fn deciding(&self, internal: &Internal, found: &mut Vec<(String, String)>) {
        let wrong = match internal {
            Internal::Declared(_) => Vec::new(),
            Internal::Unread(table) => unread(table),
            Internal::Decided(decided) => self.misdecided(decided),
        };
        found.extend(wrong.into_iter().map(|what| (self.at("network"), what)));
    }

    fn misdecided(&self, decided: &Decided) -> Vec<String> {
        let named = if self.namespaced(&decided.setting) {
            self.settled(&decided.setting)
        } else {
            Some(format!(
                "names {}, which is not written {}{NAMESPACED}<name> in its own namespace",
                decided.setting, self.namespace
            ))
        };
        named
            .map(|why| format!("internal.{SETTING} {why}"))
            .into_iter()
            .chain(decided.texts().into_iter().filter_map(|(key, text)| {
                undescribed(text).map(|why| format!("internal.{key} {why}"))
            }))
            .collect()
    }

    /// Whether it reads `setting` anywhere but in the `network.internal` it declares.
    fn reads(&self, setting: &str) -> bool {
        self.env
            .values()
            .any(|value| matches!(value, Value::Setting(read) if read.setting == setting))
            || self
                .schedule
                .is_some_and(|schedule| schedule.setting == setting)
            || self.egress.is_some_and(|egress| {
                egress
                    .opens
                    .iter()
                    .any(|opens| opens.settings.iter().any(|named| named == setting))
            })
    }

    /// The setting deciding whether it is held inside the stack, where one does.
    fn decided(&self) -> Option<&str> {
        let decided = self.network?.internal.decided()?;
        Some(decided.setting.as_str())
    }
}

/// What is wrong with a table that does not hold exactly [`KEYS`], each as text.
fn unread(table: &BTreeMap<String, Constant>) -> Vec<String> {
    let missing = KEYS
        .into_iter()
        .filter(|key| !table.contains_key(*key))
        .map(|key| format!("internal names no {key}, and a setting is named with {KEYS:?}"));
    let unfit = table.iter().filter_map(|(key, value)| {
        if !KEYS.contains(&key.as_str()) {
            return Some(format!(
                "internal names {key}, and a setting is named with {KEYS:?} and nothing else"
            ));
        }
        (!matches!(value, Constant::Text(_))).then(|| format!("internal.{key} is not text"))
    });
    missing.chain(unfit).collect()
}

/// Each of one manifest's `services` whose setting deciding whether it is held inside the
/// stack is read elsewhere in it, by a variable, a schedule or another service, each as
/// where and what.
#[must_use]
pub fn shared(services: &[Container<'_>]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for service in services {
        let Some(setting) = service.decided() else {
            continue;
        };
        for other in services {
            if other.reads(setting) || (other.id != service.id && other.decided() == Some(setting))
            {
                found.push((
                    service.at("network"),
                    format!(
                        "internal.{SETTING} names {setting}, which service {} reads too, and a \
                         setting deciding this decides nothing else",
                        other.id
                    ),
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests;
