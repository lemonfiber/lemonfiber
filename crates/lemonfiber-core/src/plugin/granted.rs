//! What crosses to a third-party plugin because the operator granted it.

use serde::{Deserialize, Serialize};

/// A credential the operator granted a third-party plugin, another service's or the
/// operator's own, named by the setting it is held under and never by its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(try_from = "Written", into = "Written")]
#[schemars(with = "Written", rename = "PluginGrant")]
pub struct Grant {
    /// The setting the credential is held under, as the credentials read names it.
    pub credential: String,
    /// Whose credential it is.
    pub owner: Owner,
    /// The capability of the plugin's own it was granted to fill, or on a grant an ask
    /// carries, the capability the plugin's service asks for.
    pub serves: String,
    /// The plugin's service whose ask a connection carries the credential for, or which
    /// fills the capability an operator's credential is handed for; absent on a grant a
    /// secret asks.
    pub asks: Option<String>,
    /// When the operator approved it, as the record stamps every change.
    /// Absent on an offer's account of a grant, which nobody has approved yet.
    pub at: Option<crate::instant::Instant>,
}

/// Whose credential a grant carries.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    /// The service of this id's.
    Service(String),
    /// The operator's own, which the core hands a capability's filler over its contract.
    Operator,
}

impl Owner {
    /// Whose it is as it is written, and the service it names, where a service's.
    #[must_use]
    pub fn written(&self) -> (Whose, Option<String>) {
        match self {
            Self::Service(of) => (Whose::Service, Some(of.clone())),
            Self::Operator => (Whose::Operator, None),
        }
    }

    /// The service whose credential it is, where a service's.
    #[must_use]
    pub fn service(&self) -> Option<&str> {
        match self {
            Self::Service(of) => Some(of),
            Self::Operator => None,
        }
    }
}

/// Whose credential a grant carries, as every surface reads it.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "GrantOwner")]
pub enum Whose {
    /// Another service's, which `of` names.
    #[default]
    Service,
    /// The operator's own, with no `of`.
    Operator,
}

/// A grant as the record, the journal and every reading write it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginGrant")]
struct Written {
    /// The setting the credential is held under, as the credentials read names it.
    credential: String,
    /// Whose credential it is: a service's, which `of` names, or the operator's own; a
    /// service's where it is not written.
    #[serde(default)]
    owner: Whose,
    /// The service whose credential it is; absent on the operator's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    of: Option<String>,
    /// The capability of the plugin's own it was granted to fill, or on a grant an ask
    /// carries, the capability the plugin's service asks for.
    #[serde(rename = "for")]
    serves: String,
    /// The plugin's service whose ask a connection carries the credential for, or which
    /// fills the capability an operator's credential is handed for; absent on a grant a
    /// secret asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    asks: Option<String>,
    /// When the operator approved it, as the record stamps every change.
    /// Absent on an offer's account of a grant, which nobody has approved yet.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::instant::kept_option"
    )]
    at: Option<crate::instant::Instant>,
}

impl TryFrom<Written> for Grant {
    type Error = String;

    fn try_from(written: Written) -> Result<Self, Self::Error> {
        let owner = match (written.owner, written.of) {
            (Whose::Service, Some(of)) => Owner::Service(of),
            (Whose::Operator, None) => Owner::Operator,
            (Whose::Service, None) => {
                return Err(format!(
                    "the grant of {} is a service's and names no service",
                    written.credential
                ))
            }
            (Whose::Operator, Some(_)) => {
                return Err(format!(
                    "the grant of {} is the operator's and names a service",
                    written.credential
                ))
            }
        };
        Ok(Self {
            credential: written.credential,
            owner,
            serves: written.serves,
            asks: written.asks,
            at: written.at,
        })
    }
}

impl From<Grant> for Written {
    fn from(grant: Grant) -> Self {
        let (owner, of) = grant.owner.written();
        Self {
            credential: grant.credential,
            owner,
            of,
            serves: grant.serves,
            asks: grant.asks,
            at: grant.at,
        }
    }
}

impl Grant {
    /// How the offer names it, and how the operator approves it: `<setting>@<plugin>`.
    #[must_use]
    pub fn approval(&self, plugin: &str) -> String {
        approval(&self.credential, plugin)
    }

    /// Whether it is a grant of the credential held as `credential` whose owner is `owner`,
    /// which is all a grant lets cross.
    #[must_use]
    pub fn covers(&self, credential: &str, owner: &Owner) -> bool {
        self.credential == credential && self.owner == *owner
    }

    /// Whether it is a media server administrator's username and password, which the
    /// plugin's request service signs in through that server with: carried for its ask of
    /// the identity source, and held as an administrator's password is.
    #[must_use]
    pub fn signs_in_as_administrator(&self) -> bool {
        self.asks.is_some()
            && self.serves == lemonfiber_contract::capabilities::identity::source::CAPABILITY
            && self
                .credential
                .ends_with(crate::config::ADMIN_PASSWORD_SUFFIX)
    }

    /// Whether it is a grant of the same credential of the same owner as `other`.
    #[must_use]
    pub fn alike(&self, other: &Self) -> bool {
        self.covers(&other.credential, &other.owner)
    }

    /// The service whose credential it is, where a service's.
    #[must_use]
    pub fn of(&self) -> Option<&str> {
        self.owner.service()
    }
}

/// How a grant of `credential` to `plugin` is named in an offer and approved.
#[must_use]
pub fn approval(credential: &str, plugin: &str) -> String {
    format!("{credential}@{plugin}")
}

/// The command that grants a plugin a credential waiting for a grant, before the plugin and
/// the setting it names.
pub const GRANTING: &str = "lemonfiber credentials grant";

/// The command that replaces a credential, before the setting it names: what takes back a
/// copy a plugin kept once its grant ended.
pub const ROTATING: &str = "lemonfiber credentials --rotate";

/// The command that grants `plugin` the credential held as `credential`, where it waits.
#[must_use]
pub fn grant_command(plugin: &str, credential: &str) -> String {
    format!(
        "{GRANTING} {} {}",
        crate::shell::word(plugin),
        crate::shell::word(credential)
    )
}

/// The command that replaces the credential held as `credential`.
#[must_use]
pub fn rotate_command(credential: &str) -> String {
    format!("{ROTATING} {}", crate::shell::word(credential))
}

/// One credential that would cross to a plugin, as the reading states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginGranting")]
pub struct Granting {
    /// The setting the credential is held under, as the credentials read names it.
    pub credential: String,
    /// Whose credential it is: a service's, which `of` names, or the operator's own.
    pub owner: Whose,
    /// The service whose credential it is; absent on the operator's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// The capability of the plugin's own it would be granted to fill, or the capability
    /// the plugin's service asks for.
    #[serde(rename = "for")]
    pub serves: String,
    /// The plugin's service whose ask a connection would carry it for, or which would fill
    /// the capability an operator's credential is handed for; absent on a grant a secret
    /// asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
    /// What approving it, or declining it, is written as, apart from the offer.
    pub approval: String,
}

/// Every credential that would cross to the plugin `installed` records, in the order the
/// record keeps them.
#[must_use]
pub fn granting(installed: &super::installed::Installed) -> Vec<Granting> {
    installed
        .granted
        .iter()
        .map(|grant| {
            let (owner, of) = grant.owner.written();
            Granting {
                credential: grant.credential.clone(),
                owner,
                of,
                serves: grant.serves.clone(),
                asks: grant.asks.clone(),
                approval: grant.approval(&installed.plugin),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
