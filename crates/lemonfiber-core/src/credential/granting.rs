//! The credentials granted to third-party plugins, those waiting for a grant, and what
//! granting, revoking or otherwise ending one came to.

use serde::Serialize;

/// A credential granted to a third-party plugin, another service's or the operator's own,
/// named by the setting it is held under and never by its value; or a service of any plugin
/// let reach the core from behind its fence, named `core`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "CredentialGranted")]
pub struct Granted {
    /// The plugin it is granted to.
    pub plugin: String,
    /// The setting the credential is held under, as the inventory names it.
    pub credential: String,
    /// Whose credential it is: a service's, which `of` names, the operator's own, or the
    /// core's, where it lets the service `asks` names reach it.
    pub owner: crate::plugin::Whose,
    /// The service whose credential it is; absent on the operator's own and the core's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// The capability of the plugin's own it was granted to fill, or the capability the
    /// plugin's service asks for.
    #[serde(rename = "for")]
    pub serves: String,
    /// The plugin's service whose ask a connection carries it for, or which fills the
    /// capability an operator's credential is handed for; absent on a grant a secret asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
    /// Whether it is granted, or waits for the operator to grant it.
    pub state: GrantState,
    /// When the operator approved it, where the record says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<crate::instant::Instant>,
}

/// Whether a credential crosses to a third-party plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "CredentialGrantState")]
pub enum GrantState {
    /// The operator granted it, and it crosses.
    Granted,
    /// An ask or a secret of the plugin would carry it, or a service of the plugin fills the
    /// capability an operator's credential is handed for, and no grant lets it cross: it
    /// was declined, never asked, or the service whose credential it is came to be reached
    /// after the plugin's install or replaced the one its grant was given for.
    Waiting,
}

impl Granted {
    /// What the service it lets through reaches the core to do.
    #[must_use]
    pub fn purpose(&self) -> &'static str {
        crate::plugin::purpose(&self.serves)
    }

    /// The command that gives it.
    #[must_use]
    pub fn given_by(&self) -> String {
        crate::plugin::grant_command(&self.plugin, &self.credential)
    }

    /// The command that ends it.
    #[must_use]
    pub fn ended_by(&self) -> String {
        crate::plugin::revoke_command(&self.plugin, &self.credential)
    }

    /// `grant`, as the plugin `plugin` holds it.
    #[must_use]
    pub fn of(plugin: &str, grant: &crate::plugin::Grant) -> Self {
        let (owner, of) = grant.owner.written();
        Self {
            plugin: plugin.to_owned(),
            credential: grant.credential.clone(),
            owner,
            of,
            serves: grant.serves.clone(),
            asks: grant.asks.clone(),
            state: GrantState::Granted,
            at: grant.at,
        }
    }

    /// `grant`, which `plugin` waits for.
    #[must_use]
    pub fn waiting(plugin: &str, grant: &crate::plugin::Grant) -> Self {
        Self {
            state: GrantState::Waiting,
            at: None,
            ..Self::of(plugin, grant)
        }
    }

    /// Every grant the plugins in `installed` hold, in the order they are recorded.
    #[must_use]
    pub fn every(installed: &[crate::plugin::Installed]) -> Vec<Self> {
        installed
            .iter()
            .flat_map(|one| one.granted.iter().map(|grant| Self::of(&one.plugin, grant)))
            .collect()
    }
}

/// A grant that ended, with what the plugin may still hold of it: nothing where it let a
/// service reach the core, whose keys stopped with it.
///
/// lemonfiber writes the plugin's entries again without the credential, and cannot take
/// back a copy the plugin's service already keeps in its own database or configuration;
/// replacing the credential is what does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "CredentialGrantEnded")]
pub struct Ended {
    /// The grant it was.
    pub grant: Granted,
    /// Whether the plugin may still hold what crossed, which it may of any credential.
    pub held: bool,
    /// The command that replaces the credential, taking back any copy the plugin kept; absent
    /// where nothing crossed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate: Option<String>,
}

impl Ended {
    /// `grant`, which `plugin` held and which ended.
    #[must_use]
    pub fn of(plugin: &str, grant: &crate::plugin::Grant) -> Self {
        Self {
            grant: Granted::of(plugin, grant),
            held: grant.reaching().is_none(),
            rotate: grant
                .reaching()
                .is_none()
                .then(|| crate::plugin::rotate_command(&grant.credential)),
        }
    }
}

/// What granting one credential waiting for a grant came to, or would come to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "CredentialGiven")]
pub struct Given {
    /// The grant it gives.
    pub grant: Granted,
    /// The plugin's services that read the credential, restarted once it is handed over.
    pub restarts: Vec<String>,
    /// The name this reading goes by, which the grant takes as its yes.
    pub agreement: String,
    /// Whether the grant was given, rather than read or rehearsed.
    pub given: bool,
    /// Why its services did not restart, where they did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unrestarted: Option<crate::error::Reason>,
    /// What became of its services reaching the core, once a grant letting them was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core: Option<CoreReached>,
}

/// What became of a plugin's services reaching the core once the operator let them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct CoreReached {
    /// Why their fences stay closed, where they do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<String>,
    /// Each connection to the core they were given, with what it came to.
    pub wirings: Vec<crate::seed::Wiring>,
}

/// What revoking one grant came to, or would come to: a credential's, or everything that lets a
/// plugin reach the core, its approval and the keys the core made it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "CredentialRevoked")]
pub struct Revoked {
    /// The grant it ends; absent where the plugin holds only keys the core made it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<Granted>,
    /// Each key the core made that it drops, which opens nothing any more once it ended.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<super::CoreKey>,
    /// The plugin's services that read the credential, restarted once it is withdrawn.
    pub restarts: Vec<String>,
    /// The name this reading goes by, which the revoke takes as its yes.
    pub agreement: String,
    /// Whether it was ended, rather than read or rehearsed.
    pub ended: bool,
    /// Whether the plugin may still hold what crossed, which it may of any credential.
    pub held: bool,
    /// The command that replaces the credential, taking back any copy the plugin kept; absent
    /// where nothing crossed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate: Option<String>,
    /// Why its services did not restart, where they did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unrestarted: Option<crate::error::Reason>,
}
