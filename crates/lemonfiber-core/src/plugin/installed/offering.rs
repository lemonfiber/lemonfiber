//! What an adapter is handed once the operator gives it, and runs without until then.

use super::{Installed, Placed};
use crate::plugin::declared::Secret;

/// What gives a secret only the operator holds, before the secret's name.
pub const GIVING: &str = "lemonfiber settings secret";

/// One secret an adapter runs without, for the operator to give or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered<'a> {
    /// The name the secret is given under, the plugin's and its own.
    pub name: String,
    /// The secret, as the plugin declares it.
    pub secret: &'a Secret,
    /// The adapter it is handed to.
    pub adapter: &'a Placed,
}

impl Installed {
    /// Each secret only the operator holds that an adapter of this plugin is handed once it
    /// is given, and runs without until then.
    pub fn offered(&self) -> impl Iterator<Item = Offered<'_>> {
        self.declared
            .secrets
            .iter()
            .filter(|secret| secret.optional())
            .flat_map(move |secret| {
                self.services
                    .iter()
                    .filter(|placed| placed.upstream.values().any(|id| *id == secret.id))
                    .map(move |adapter| Offered {
                        name: crate::settings::named(&self.plugin, &secret.id),
                        secret,
                        adapter,
                    })
            })
    }
}
