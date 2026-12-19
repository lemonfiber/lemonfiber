//! A substitute standing in for the bundle's choice of a capability, as an operator puts
//! one in its place: installed from what this build offers, or from its checkout where the
//! bundle neither ships nor offers it, after the plugin it stands in for where no form
//! installed that one, chosen to fill the capability, and given the settings it is asked
//! with.

use std::path::PathBuf;

use super::core::{strings_under, Core, Ran, WITHHELD};

/// What every download capability is named under.
const DOWNLOADS: &str = "download.";

/// Why the arm chooses the substitute, as the choice records it.
const BECAUSE: &str = "the substitutes arm proves it stands in";

/// Where a settings change says whether it was made.
const APPLIED: &str = "/data/change/applied";

/// A substitute put in place of the bundle's choice, debugged with each setting's value
/// withheld.
#[derive(Clone)]
pub struct Substitution {
    /// The substitute's `[plugin].id`.
    pub plugin: String,
    /// The capability it stands in for.
    pub capability: String,
    /// Each further capability it is chosen to fill as it is put in place, where its
    /// install contests what fills it.
    pub also: Vec<String>,
    /// The plugin it replaces: the one the bundle fills the capability with, or one the
    /// bundle offers for a capability only the core asks.
    pub stands_in_for: String,
    /// Each setting it is given, as `settings set` names it, with its value.
    pub settings: Vec<(String, String)>,
    /// The checkout it is installed from, where the bundle neither ships nor offers it.
    pub tree: Option<PathBuf>,
    /// Whether its arm carries the grab on to the release downloaded and imported.
    pub imports: bool,
}

impl std::fmt::Debug for Substitution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let settings: Vec<(&str, &str)> = self
            .settings
            .iter()
            .map(|(setting, _)| (setting.as_str(), WITHHELD))
            .collect();
        f.debug_struct("Substitution")
            .field("plugin", &self.plugin)
            .field("capability", &self.capability)
            .field("also", &self.also)
            .field("stands_in_for", &self.stands_in_for)
            .field("settings", &settings)
            .field("tree", &self.tree)
            .field("imports", &self.imports)
            .finish()
    }
}

impl Substitution {
    /// Whether it stands in for a download client.
    #[must_use]
    pub fn downloads(&self) -> bool {
        self.capability.starts_with(DOWNLOADS)
    }

    /// Every service of the part it stands in for, which its choice stops.
    #[must_use]
    pub fn passed_over(&self) -> Vec<String> {
        super::services_of(&self.stands_in_for)
            .iter()
            .filter_map(|service| service.get("id").and_then(toml::Value::as_str))
            .map(str::to_owned)
            .collect()
    }

    /// Install the plugin it stands in for and then it, each where the stack's own forms
    /// did not, choose it for its capability and each of [`Self::also`], and give it its
    /// settings, each step held to succeeding.
    ///
    /// # Errors
    ///
    /// The first step that did not, with what was said.
    pub fn made(&self, core: &Core) -> Result<(), String> {
        let installed = strings_under(&core.run(&["plugin", "installed"], "").said, "plugin");
        let from = self
            .tree
            .as_ref()
            .map_or_else(|| self.plugin.clone(), |tree| tree.display().to_string());
        for (plugin, source) in [
            (&self.stands_in_for, &self.stands_in_for),
            (&self.plugin, &from),
        ] {
            if !installed.contains(plugin) {
                held(
                    &core.approved_installs(&["plugin", "install", source]),
                    &format!("installing {plugin}"),
                )?;
            }
        }
        for capability in std::iter::once(&self.capability).chain(&self.also) {
            self.chosen_for(core, capability)?;
        }
        for (setting, value) in &self.settings {
            let set = core.agreed(&["settings", "set", &format!("{setting}={value}")]);
            held(&set, setting)?;
            if set.said.pointer(APPLIED) != Some(&serde_json::Value::Bool(true)) {
                return Err(format!("{setting} was not applied:\n{}", set.printed));
            }
        }
        Ok(())
    }

    /// It chosen to fill `capability`, by the service of it that provides it.
    ///
    /// # Errors
    ///
    /// Where none of its services provides it, or the choice does not succeed.
    fn chosen_for(&self, core: &Core, capability: &str) -> Result<(), String> {
        let services = self.tree.as_ref().map_or_else(
            || super::services_of(&self.plugin),
            |tree| super::services_in(tree),
        );
        let service = super::provider(&services, capability)
            .ok_or_else(|| format!("no service of {} provides {capability}", self.plugin))?;
        held(
            &core.agreed(&["wiring", "fill", capability, &service, "--reason", BECAUSE]),
            "the choice",
        )
    }
}

/// `ran`, where it succeeded, or `what` and what it said.
fn held(ran: &Ran, what: &str) -> Result<(), String> {
    if ran.succeeded {
        Ok(())
    } else {
        Err(format!("{what} failed:\n{}", ran.printed))
    }
}
