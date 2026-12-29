//! What lemonfiber writes into the `upstream.json` of a service that is an adapter.

use std::collections::BTreeMap;

use super::Placed;

impl Placed {
    /// Each field of the `upstream.json` lemonfiber writes for it, to the setting of the
    /// secret of `plugin` that field holds.
    #[must_use]
    pub fn upstream_held(&self, plugin: &str) -> BTreeMap<String, String> {
        self.upstream
            .iter()
            .map(|(field, secret)| (field.clone(), crate::settings::named(plugin, secret)))
            .collect()
    }

    /// The settings of the secrets of `plugin` lemonfiber writes into its `upstream.json`.
    #[must_use]
    pub fn upstream_settings(&self, plugin: &str) -> Vec<String> {
        self.upstream_held(plugin).into_values().collect()
    }
}
