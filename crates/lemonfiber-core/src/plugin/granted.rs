//! What crosses to a plugin, or lets it reach the core, because the operator granted it.

use serde::{Deserialize, Serialize};

/// A credential the operator granted a third-party plugin, another service's or the
/// operator's own, named by the setting it is held under and never by its value; or, named
/// [`CORE`], one service of any plugin let reach the core from behind its fence.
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
    /// The core itself, which the plugin's service reaches from behind its fence.
    Core,
}

/// What a grant letting a service reach the core from behind its fence is named, in place
/// of a setting: approved as `core@<plugin>` for every service of the plugin at once.
pub const CORE: &str = "core";

impl Owner {
    /// Whose it is as it is written, and the service it names, where a service's.
    #[must_use]
    pub fn written(&self) -> (Whose, Option<String>) {
        match self {
            Self::Service(of) => (Whose::Service, Some(of.clone())),
            Self::Operator => (Whose::Operator, None),
            Self::Core => (Whose::Core, None),
        }
    }

    /// The service whose credential it is, where a service's.
    #[must_use]
    pub fn service(&self) -> Option<&str> {
        match self {
            Self::Service(of) => Some(of),
            Self::Operator | Self::Core => None,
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
    /// The core itself, with no `of`: `asks` names the service let reach it.
    Core,
}

/// A grant as the record, the journal and every reading write it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginGrant")]
struct Written {
    /// The setting the credential is held under, as the credentials read names it.
    credential: String,
    /// Whose credential it is: a service's, which `of` names, the operator's own, or the
    /// core's, which `asks` names the service let reach it of; a service's where it is not
    /// written.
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
            (Whose::Core, None) if written.asks.is_some() && written.credential == CORE => {
                Owner::Core
            }
            (Whose::Core, _) => {
                return Err(format!(
                    "the grant of {} is the core's and does not name the one service it lets \
                     reach it",
                    written.credential
                ))
            }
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

impl Written {
    /// Whether it names the service it is about: the one whose credential it is, or the one let
    /// reach the core.
    const fn names_its_service(&self) -> bool {
        match self.owner {
            Whose::Service => self.of.is_some(),
            Whose::Core => self.asks.is_some(),
            Whose::Operator => true,
        }
    }
}

/// The grants a record holds, one that does not name its service counting as none, so that it
/// lets nothing through and its credential waits as one nobody approved does.
///
/// # Errors
///
/// Where the list, or any other grant in it, does not read.
pub(super) fn counted<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<Grant>, D::Error> {
    Vec::<Written>::deserialize(from)?
        .into_iter()
        .filter(Written::names_its_service)
        .map(|written| Grant::try_from(written).map_err(serde::de::Error::custom))
        .collect()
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

    /// Whether it is a grant of the same credential of the same owner as `other`; of the
    /// core's, one letting the same service reach it for the same capability.
    #[must_use]
    pub fn alike(&self, other: &Self) -> bool {
        self.covers(&other.credential, &other.owner)
            && (self.owner != Owner::Core
                || (&self.asks, &self.serves) == (&other.asks, &other.serves))
    }

    /// A grant letting `service` reach the core from behind its fence, for `capability`.
    #[must_use]
    pub fn of_the_core(service: &str, capability: &str) -> Self {
        Self {
            credential: CORE.to_owned(),
            owner: Owner::Core,
            serves: capability.to_owned(),
            asks: Some(service.to_owned()),
            at: None,
        }
    }

    /// The service it lets reach the core, where it is a grant of that.
    #[must_use]
    pub fn reaching(&self) -> Option<&str> {
        self.asks.as_deref().filter(|_| self.owner == Owner::Core)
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

/// The command that ends a plugin's grant, before the plugin and what it names.
pub const REVOKING: &str = "lemonfiber credentials revoke";

/// The command that replaces a credential, before the setting it names: what takes back a
/// copy a plugin kept once its grant ended.
pub const ROTATING: &str = "lemonfiber credentials --rotate";

/// The command that grants `plugin` the credential held as `credential`, where it waits.
#[must_use]
pub fn grant_command(plugin: &str, credential: &str) -> String {
    format!("{GRANTING} {plugin} {credential}")
}

/// The command that ends `plugin`'s grant of `credential`.
#[must_use]
pub fn revoke_command(plugin: &str, credential: &str) -> String {
    format!("{REVOKING} {plugin} {credential}")
}

/// What a service reaching the core for `capability` does, as a sentence says it after *to*.
#[must_use]
pub fn purpose(capability: &str) -> &'static str {
    if capability == lemonfiber_contract::capabilities::metrics::render::CAPABILITY {
        "draw the numbers lemonfiber keeps"
    } else {
        "tell lemonfiber what happened"
    }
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

/// The services of a plugin that have to reach the core from behind their fence, with the one
/// approval that lets them all: it cannot be declined, and nothing is installed without it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginReaching")]
pub struct Reaching {
    /// The plugin that brings them.
    pub plugin: String,
    /// What approving it is written as, apart from the offer.
    pub approval: String,
    /// Each service it lets through.
    pub services: Vec<ReachingService>,
}

/// One service that has to reach the core from behind its fence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginReachingService")]
pub struct ReachingService {
    /// The service.
    pub service: String,
    /// The capability that needs the core.
    pub needs: String,
}

impl Reaching {
    /// What stops the plugin's services reaching the core, once they do.
    #[must_use]
    pub fn stopped_by(&self) -> String {
        revoke_command(&self.plugin, CORE)
    }
}

impl ReachingService {
    /// What it reaches the core to do.
    #[must_use]
    pub fn purpose(&self) -> &'static str {
        purpose(&self.needs)
    }
}

impl super::installed::Installed {
    /// Its services recorded as let reach the core, or asking to be, under its one approval;
    /// nothing where none is.
    #[must_use]
    pub fn let_through(&self) -> Vec<Reaching> {
        let services: Vec<ReachingService> = self
            .granted
            .iter()
            .filter_map(|grant| {
                Some(ReachingService {
                    service: grant.reaching()?.to_owned(),
                    needs: grant.serves.clone(),
                })
            })
            .collect();
        self.asks_for_the_core()
            .map(|approval| Reaching {
                plugin: self.plugin.clone(),
                approval,
                services,
            })
            .into_iter()
            .collect()
    }
}

/// Whether `approval` lets one of `reaching` reach the core.
#[must_use]
pub(crate) fn lets_through(reaching: &[Reaching], approval: &str) -> bool {
    reaching.iter().any(|asked| asked.approval == approval)
}

/// Every credential that would cross to the plugin `installed` records, in the order the
/// record keeps them; what lets its services reach the core is none of them.
#[must_use]
pub fn granting(installed: &super::installed::Installed) -> Vec<Granting> {
    installed
        .granted
        .iter()
        .filter(|grant| grant.reaching().is_none())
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
