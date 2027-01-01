//! The credentials the operator gave that the core hands a capability's filler over its
//! contract, and the one gate each crosses to a filler there.

use lemonfiber_contract::capabilities::{download::usenet, indexer::search};

use super::{Filler, Fillers, Holder, crosses};
use crate::plugin::Owner;

/// A credential the operator gave that the core hands a capability's filler over its
/// contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entrusted {
    /// The setting it is held under, which names it in every grant and reading.
    pub setting: &'static str,
    /// The capability whose filler is handed it.
    pub capability: &'static str,
    /// The major of that capability's contract it is handed over.
    pub major: u32,
    /// What it is called in front of the operator.
    pub what: &'static str,
}

/// The Usenet login, handed to every Usenet client with `set_provider`, named by its
/// password's setting.
pub const USENET_LOGIN: Entrusted = Entrusted {
    setting: crate::config::PROVIDER_PASS_KEY,
    capability: usenet::CAPABILITY,
    major: usenet::MAJOR,
    what: "the Usenet login",
};

/// The operator's indexer, handed to the indexer search with `add_indexer`, named by its
/// key's setting.
pub const INDEXER_KEY: Entrusted = Entrusted {
    setting: crate::config::INDEXER_APIKEY_KEY,
    capability: search::CAPABILITY,
    major: search::MAJOR,
    what: "the indexer key",
};

/// Every credential the operator gave that the core hands a capability's filler.
pub const ENTRUSTED: [Entrusted; 2] = [USENET_LOGIN, INDEXER_KEY];

impl Entrusted {
    /// The operator's credential held under `setting`, where the core hands one.
    #[must_use]
    pub fn named(setting: &str) -> Option<Self> {
        ENTRUSTED.into_iter().find(|one| one.setting == setting)
    }

    /// Every service among `fillers` it is handed to: each asked over its capability's
    /// contract that the operator's choices did not pass over.
    pub fn fillers(self, fillers: &Fillers) -> impl Iterator<Item = &Filler> {
        fillers
            .services()
            .filter(move |one| self.handed(fillers, one))
    }

    /// What each service `fillers` leaves to the operator is called that it would otherwise
    /// be handed to.
    pub(crate) fn left_alone(self, fillers: &Fillers) -> impl Iterator<Item = &str> {
        fillers
            .unmanaged()
            .filter(move |one| self.handed(fillers, one))
            .map(move |one| fillers.behind(one).name.as_str())
    }

    /// Whether `one` is asked over its capability's contract and the operator's choices did
    /// not pass it over.
    fn handed(self, fillers: &Fillers, one: &Filler) -> bool {
        !fillers.passed_over(one) && one.contracted(self.capability, self.major)
    }

    /// Whether it may be handed to `recipient`: a service of the stack's own or of a
    /// first-party plugin, or a third-party plugin's whose plugin holds the operator's
    /// grant of it.
    #[must_use]
    pub fn reaches(self, recipient: &Filler) -> bool {
        crosses(Holder::Stack, recipient.holder())
            || recipient
                .granted
                .iter()
                .any(|(setting, owner)| setting == self.setting && *owner == Owner::Operator)
    }
}

/// An operator credential a filler is not handed, because no grant covers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Withheld {
    /// The plugin whose service it is withheld from.
    pub plugin: String,
    /// The setting the credential is held under.
    pub setting: &'static str,
    /// What the credential is called in front of the operator.
    pub what: &'static str,
}

impl Withheld {
    /// The command that grants it.
    #[must_use]
    pub fn cure(&self) -> String {
        crate::plugin::grant_command(&self.plugin, self.setting)
    }

    /// Why the service the operator knows as `name` is not handed it, with the cure.
    #[must_use]
    pub fn reason(&self, name: &str) -> String {
        format!(
            "{name} is the {} plugin's, a third-party plugin, and is handed {} only once you \
             approve it: {}",
            self.plugin,
            self.what,
            self.cure()
        )
    }
}

impl Fillers {
    /// Where `entrusted` may not be handed to `asked`, the filler asked over its contract,
    /// or to the service it fronts: the plugin it is withheld from and the cure. Nothing
    /// where both may be handed it.
    #[must_use]
    pub fn withholds(&self, entrusted: Entrusted, asked: &Filler) -> Option<Withheld> {
        let fronted = self.fronted_by(asked).unwrap_or(asked);
        [asked, fronted]
            .into_iter()
            .find(|one| !entrusted.reaches(one))
            .map(|one| Withheld {
                plugin: one.brought_by().unwrap_or(&one.id).to_owned(),
                setting: entrusted.setting,
                what: entrusted.what,
            })
    }
}

#[cfg(test)]
mod tests;
