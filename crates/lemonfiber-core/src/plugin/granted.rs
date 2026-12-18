//! What crosses to a third-party plugin because the operator granted it.

use serde::{Deserialize, Serialize};

/// A credential of another service the operator granted a third-party plugin, named by
/// the setting it is held under and never by its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginGrant")]
pub struct Grant {
    /// The setting the credential is held under, as the credentials read names it.
    pub credential: String,
    /// The service whose credential it is.
    pub of: String,
    /// The capability of the plugin's own it was granted to fill, or on a grant an ask
    /// carries, the capability the plugin's service asks for.
    #[serde(rename = "for")]
    pub serves: String,
    /// The plugin's service whose ask a connection carries the credential for; absent on
    /// a grant a secret asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
    /// When the operator approved it, as the record stamps every change.
    /// Absent on an offer's account of a grant, which nobody has approved yet.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::instant::kept_option"
    )]
    pub at: Option<crate::instant::Instant>,
}

impl Grant {
    /// How the offer names it, and how the operator approves it: `<setting>@<plugin>`.
    #[must_use]
    pub fn approval(&self, plugin: &str) -> String {
        approval(&self.credential, plugin)
    }

    /// Whether it is a grant of the credential held as `credential` by the service `of`,
    /// which is all a grant lets cross.
    #[must_use]
    pub fn covers(&self, credential: &str, of: &str) -> bool {
        self.credential == credential && self.of == of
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

    /// Whether it is a grant of the same credential of the same service as `other`.
    #[must_use]
    pub fn alike(&self, other: &Self) -> bool {
        self.covers(&other.credential, &other.of)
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
    format!("{GRANTING} {plugin} {credential}")
}

/// The command that replaces the credential held as `credential`.
#[must_use]
pub fn rotate_command(credential: &str) -> String {
    format!("{ROTATING} {credential}")
}

/// One credential that would cross to a plugin, as the reading states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginGranting")]
pub struct Granting {
    /// The setting the credential is held under, as the credentials read names it.
    pub credential: String,
    /// The service whose credential it is.
    pub of: String,
    /// The capability of the plugin's own it would be granted to fill, or the capability
    /// the plugin's service asks for.
    #[serde(rename = "for")]
    pub serves: String,
    /// The plugin's service whose ask a connection would carry it for; absent on a grant
    /// a secret asks.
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
        .map(|grant| Granting {
            credential: grant.credential.clone(),
            of: grant.of.clone(),
            serves: grant.serves.clone(),
            asks: grant.asks.clone(),
            approval: grant.approval(&installed.plugin),
        })
        .collect()
}

#[cfg(test)]
mod tests;
