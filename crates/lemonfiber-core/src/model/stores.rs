use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Every setting and secret the stack's services read, and what changing a setting came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SettingsReport {
    /// Every setting, in name order.
    pub settings: Vec<SettingRead>,
    /// Every secret a service's environment names, in name order, never with its value.
    pub secrets: Vec<SecretRead>,
    /// The change asked for, where one was.
    pub change: Option<SettingChange>,
    /// The secret the operator entered, where this answers one entered, never with its
    /// value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entered: Option<SecretEntered>,
    /// The services held back until the operator gives what they need to start, each
    /// with what it waits for, as status names them.
    pub waiting: Vec<Waiting>,
    /// Whether this was a rehearsal.
    pub rehearsed: bool,
    /// The operator's overlay and every service it changes, where there is one: merged
    /// over the project this run would start, and held to nothing lemonfiber vets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unvetted: Option<crate::model::Unvetted>,
    /// Each step after the act that did not come through, with why and what to do about it. The
    /// act held and is not undone for it. Absent where every such step came through, where the
    /// act owed none, and on a rehearsal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsettled: Vec<super::Unsettled>,
    /// What is said of each monitor the outside watcher lost to the act, its history with it,
    /// or would lose on a reading, or why it kept one back. Absent where it lost none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watched: Option<String>,
    /// Each of lemonfiber's own guards this act moved onto its plugin after its own
    /// change, or on a reading would move, for good and with no yes of its own; one it
    /// could not move stays on offer and says why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<crate::update::run::Moved>,
}

/// One setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SettingRead {
    /// Its name.
    pub name: String,
    /// Whose it is.
    pub whose: Owner,
    /// Each service that reads it.
    pub readers: Vec<Reader>,
    /// The operator's value, where one is recorded.
    pub value: Option<String>,
    /// What the core reads while no value is recorded, for one of the core's own settings
    /// that holds anything then; a service's setting has its manifest's on each reader.
    pub default: Option<String>,
    /// The environment file's key it is held under, where it is held there.
    pub environment: Option<String>,
    /// Every value it accepts, where its manifest declares them.
    pub choices: Option<Vec<Choosable>>,
    /// What it is for, where its manifest, or the core for one of its own, says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// What the value recorded has its readers do, where that is worth saying: answer at any
    /// address, or leave out an entry they cannot read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// One secret, without its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SecretRead {
    /// Its name.
    pub name: String,
    /// Whose it is.
    pub whose: Owner,
    /// Each service that reads it.
    pub readers: Vec<Reader>,
    /// Where its value came from, where one is held or granted.
    pub from: Option<SecretFrom>,
    /// Whether a value is held.
    pub held: bool,
}

/// A secret the operator entered for a service waiting for it, never with its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SecretEntered {
    /// The secret, as the settings read names it.
    pub secret: String,
    /// Whose it is.
    pub whose: Owner,
    /// Whether a value is held now: false only on a rehearsal, which keeps nothing.
    pub held: bool,
    /// Every running service that reads it, restarted to read it.
    pub restarts: Vec<String>,
    /// Every service held back that it starts, having given the last thing it waited for.
    pub starts: Vec<String>,
    /// Every service held back that it releases while no running form holds it, which the
    /// next start of a form holding it starts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deferred: Vec<String>,
    /// Why the services it restarts or starts were not, or could not be on a reading that
    /// writes nothing, where that is so.
    pub unrestarted: Option<crate::error::Reason>,
    /// Each claim the first start of a service it starts asked, as a seed reports one: a
    /// part somebody else holds reads as refused and was left running. On a rehearsal, each
    /// claim it would ask.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claimed: Vec<crate::seed::Wiring>,
    /// Each proof owed a service it starts, with what asking it came to.
    pub proved: Vec<crate::plugin::Proving>,
    /// Every service it started that was stopped again because a proof owed it did not
    /// hold.
    pub stopped: Vec<String>,
    /// Every service it started that a proof owed it did not hold for and that could not
    /// be stopped again, each with why.
    pub unstopped: Vec<Unstopped>,
    /// Each part lemonfiber's record says it holds that its start left running, since who
    /// holds it could not be checked, with the adapter asked and why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unchecked: Vec<crate::model::Unchecked>,
    /// Why the proofs owed the services it started could not be asked, or what they came to
    /// could not be kept, where it could not.
    pub unasked: Option<String>,
}

/// A service an act started that a proof owed it did not hold for, left running because it
/// could not be stopped again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Unstopped {
    /// The service.
    pub service: String,
    /// Why it could not be stopped.
    pub because: String,
}

/// Whose a setting or a secret is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, schemars::JsonSchema)]
#[serde(tag = "of", rename_all = "kebab-case")]
pub enum Owner {
    /// The core's.
    Core,
    /// A plugin's, or a stack service's, by its namespace.
    Namespace {
        /// The namespace.
        namespace: String,
    },
}

/// Where a secret's value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SecretFrom {
    /// The operator entered it.
    Operator,
    /// A recipe captured it.
    Recipe,
    /// It is another service's credential, granted to cross.
    Granted,
    /// lemonfiber made it at install.
    Minted,
}

/// One service reading a setting or a secret.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, schemars::JsonSchema)]
pub struct Reader {
    /// The service.
    pub service: String,
    /// The variable it is read into, `schedule` where the setting names when the service
    /// runs, or `egress` where it opens hosts outside the machine to the service.
    pub variable: String,
    /// What the service's manifest declares while no value is recorded.
    pub default: Option<String>,
    /// The values of other settings under which the variable is written: each setting
    /// with the values it has to hold one of.
    pub needs: BTreeMap<String, Vec<String>>,
    /// Whether those settings hold what it needs now.
    pub met: bool,
}

/// One value a setting accepts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Choosable {
    /// The value.
    pub value: String,
    /// The values of other settings under which it is a choice: each setting with the
    /// values it has to hold one of, and none where it always is.
    pub needs: BTreeMap<String, Vec<String>>,
    /// Whether it is a choice now.
    pub open: bool,
    /// What choosing it means, where its manifest, or the core for one of its own, says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A change to one or more settings, made in one act.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SettingChange {
    /// Each setting the act moves, in name order.
    pub settings: Vec<SettingMove>,
    /// Every service whose entry the change regenerates.
    pub regenerates: Vec<String>,
    /// Every running service the change restarts.
    pub restarts: Vec<String>,
    /// Every service held back that the change starts, having given the last thing it
    /// waited for.
    pub starts: Vec<String>,
    /// Every service held back that the change releases while no running form holds it,
    /// which the next start of a form holding it starts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deferred: Vec<String>,
    /// Whether it was written.
    pub applied: bool,
    /// What this reading names itself, part by part.
    pub agreement: String,
    /// Why the services it restarts were not restarted, or could not be on a reading that
    /// writes nothing, where that is so.
    pub unrestarted: Option<crate::error::Reason>,
    /// The services held back once the change is made, each with what it waits for.
    pub waiting: Vec<Waiting>,
    /// Each claim the first start of a service it starts asked, as a seed reports one: a
    /// part somebody else holds reads as refused and was left running. On a rehearsal, each
    /// claim it would ask.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claimed: Vec<crate::seed::Wiring>,
    /// Each proof owed a service it starts, with what asking it came to.
    pub proved: Vec<crate::plugin::Proving>,
    /// Every service it started that was stopped again because a proof owed it did not
    /// hold.
    pub stopped: Vec<String>,
    /// Every service it started that a proof owed it did not hold for and that could not
    /// be stopped again, each with why.
    pub unstopped: Vec<Unstopped>,
    /// Each part lemonfiber's record says it holds that its start left running, since who
    /// holds it could not be checked, with the adapter asked and why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unchecked: Vec<crate::model::Unchecked>,
    /// Why the proofs owed the services it started could not be asked, or what they came to
    /// could not be kept, where it could not.
    pub unasked: Option<String>,
}

/// One setting a change moves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SettingMove {
    /// The setting.
    pub setting: String,
    /// What it holds now.
    pub was: Option<String>,
    /// What it is to hold, or nothing where it is cleared.
    pub value: Option<String>,
    /// What moving it costs, where it costs anything.
    pub consequence: Option<String>,
    /// What it falls back to while it holds no operator value, read with the change in
    /// place.
    pub default: SettingDefault,
}

/// What a setting falls back to while it holds no operator value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "of", rename_all = "kebab-case")]
pub enum SettingDefault {
    /// One of the core's own settings, with what the core reads while none is recorded.
    Core {
        /// The value.
        value: String,
    },
    /// The one default every reader whose `needs` are met declares. Empty is empty by
    /// default.
    Declared {
        /// The value.
        value: String,
    },
    /// Each reader's own, where the readers whose `needs` are met declare different ones.
    PerReader {
        /// Every reader, those whose `needs` are unmet included.
        readers: Vec<ReaderDefault>,
    },
    /// Nothing declares one, so nothing is written for it.
    #[serde(rename = "none")]
    Nothing,
}

impl SettingDefault {
    /// The one value it falls back to, where there is one.
    #[must_use]
    pub fn value(&self) -> Option<&str> {
        match self {
            Self::Core { value } | Self::Declared { value } => Some(value),
            Self::PerReader { .. } | Self::Nothing => None,
        }
    }

    /// That value as a sentence says it, `empty` for an empty one.
    #[must_use]
    pub fn said(&self) -> Option<&str> {
        self.value()
            .map(|value| if value.is_empty() { EMPTY } else { value })
    }
}

/// How a sentence says a default that is empty.
const EMPTY: &str = "empty";

/// One reader's own default for a setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ReaderDefault {
    /// The service.
    pub service: String,
    /// The variable it is read into.
    pub variable: String,
    /// What its manifest declares while no value is recorded, where it declares one.
    pub default: Option<String>,
    /// Whether the settings it needs hold what it needs, so the variable is written.
    pub met: bool,
}

/// A service held back until the operator gives what it needs to start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Waiting {
    /// The service.
    pub service: String,
    /// Everything it waits for.
    pub wants: Vec<Wanted>,
}

/// One thing a service waits for, never with its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Wanted {
    /// A setting only the operator holds, or one holding a value outside its choices.
    Setting {
        /// The setting.
        setting: String,
        /// The values it accepts, where it declares choices.
        choices: Option<Vec<String>>,
        /// What it is for, where its manifest says.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
    /// A secret nobody has entered.
    Secret {
        /// The secret, by its name in the secret store.
        secret: String,
    },
    /// The service it runs through, which is held back itself.
    Service {
        /// That service.
        service: String,
    },
    /// The service of its plugin it runs beside, which is held back itself: the one it is
    /// declared `with`, or the first of those naming it in `joins`.
    Beside {
        /// That service.
        service: String,
    },
    /// That whoever left the household is kept out of the accounts a restore brought back,
    /// which `lemonfiber up` does first.
    Household {
        /// Who could not be, and why, where that was tried.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
}

impl Wanted {
    /// Whether it is that whoever left the household is kept out first.
    #[must_use]
    pub const fn is_household(&self) -> bool {
        matches!(self, Self::Household { .. })
    }

    /// What it is, as a sentence names it, never with a value.
    #[must_use]
    pub fn said(&self) -> String {
        match self {
            Self::Setting {
                setting,
                choices: Some(choices),
                ..
            } if choices.is_empty() => format!(
                "the setting {setting}, which has no choice until the settings it depends on \
                 change"
            ),
            Self::Setting {
                setting,
                choices: Some(choices),
                ..
            } => format!("the setting {setting}, one of {}", choices.join(", ")),
            Self::Setting {
                setting,
                choices: None,
                ..
            } => format!("the setting {setting}"),
            Self::Secret { secret } => format!("the secret {secret}"),
            Self::Service { service } => format!("{service}, which it runs through"),
            Self::Beside { service } => format!("{service}, which it runs beside"),
            Self::Household { why } => {
                let why = why
                    .as_ref()
                    .map_or_else(String::new, |why| format!(" ({why})"));
                format!(
                    "whoever left the household to be kept out of the restored accounts, which \
                     lemonfiber up does first{why}"
                )
            }
        }
    }
}

impl Waiting {
    /// `service`, waiting for whoever left the household to be kept out of what a restore
    /// brought back, `why` naming who could not be, where that was tried.
    pub(crate) fn kept_shut(service: &str, why: Option<&str>) -> Self {
        Self {
            service: service.to_owned(),
            wants: vec![Wanted::Household {
                why: why.map(str::to_owned),
            }],
        }
    }

    /// The service and everything it waits for, as one sentence names them.
    #[must_use]
    pub fn said(&self) -> String {
        let wants: Vec<String> = self.wants.iter().map(Wanted::said).collect();
        format!("{} waits for {}", self.service, wants.join("; "))
    }
}
