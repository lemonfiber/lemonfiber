//! A substitute standing in for the bundle's choice of a capability, as an operator puts
//! one in its place: installed from what this build offers, or with the plugin it stands
//! in for from their checkouts where the bundle carries neither, chosen to fill the
//! capability, and given the settings it is asked with.

use std::path::PathBuf;

use super::core::{strings_under, Core, Ran, WITHHELD};

/// What every download capability is named under.
const DOWNLOADS: &str = "download.";

/// Why the arm chooses the substitute, as the choice records it.
const BECAUSE: &str = "the substitutes arm proves it stands in";

/// Where a settings change says whether it was made.
const APPLIED: &str = "/data/change/applied";

/// The manifest a plugin's checkout holds at its root.
const MANIFEST: &str = "plugin.toml";

/// Where a substitute and the plugin it stands in for are checked out, where the bundle
/// carries neither.
#[derive(Debug, Clone)]
pub struct Outside {
    /// The substitute's checkout.
    pub substitute: PathBuf,
    /// The checkout of the plugin it stands in for.
    pub stands_in_for: PathBuf,
}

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
    /// The plugin the bundle fills the capability with, which it replaces.
    pub stands_in_for: String,
    /// Each setting it is given, as `settings set` names it, with its value.
    pub settings: Vec<(String, String)>,
    /// Where it and the plugin it stands in for are checked out, where the bundle carries
    /// neither.
    pub outside: Option<Outside>,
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
            .field("outside", &self.outside)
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
        let services = match &self.outside {
            Some(outside) => super::services_in(&outside.stands_in_for.join(MANIFEST)),
            None => super::services_of(&self.stands_in_for),
        };
        services
            .iter()
            .filter_map(|service| service.get("id").and_then(toml::Value::as_str))
            .map(str::to_owned)
            .collect()
    }

    /// Install it where the stack's own forms did not, after the plugin it stands in for
    /// where the bundle carries neither, choose it for its capability and each of
    /// [`Self::also`], and give it its settings, each step held to succeeding.
    ///
    /// # Errors
    ///
    /// The first step that did not, with what was said.
    pub fn made(&self, core: &Core) -> Result<(), String> {
        let installed = strings_under(&core.run(&["plugin", "installed"], "").said, "plugin");
        let sources = match &self.outside {
            Some(outside) => vec![
                (
                    &self.stands_in_for,
                    outside.stands_in_for.display().to_string(),
                ),
                (&self.plugin, outside.substitute.display().to_string()),
            ],
            None => vec![(&self.plugin, self.plugin.clone())],
        };
        for (plugin, source) in sources {
            if !installed.contains(plugin) {
                held(
                    &core.approved_installs(&["plugin", "install", &source]),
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

    /// The service of it that provides `capability`, as its checkout declares it where the
    /// bundle does not carry it.
    fn providing(&self, capability: &str) -> Option<String> {
        match &self.outside {
            Some(outside) => super::providing_in(
                &super::services_in(&outside.substitute.join(MANIFEST)),
                capability,
            ),
            None => super::providing(&self.plugin, capability),
        }
    }

    /// It chosen to fill `capability`, by the service of it that provides it.
    ///
    /// # Errors
    ///
    /// Where none of its services provides it, or the choice does not succeed.
    fn chosen_for(&self, core: &Core, capability: &str) -> Result<(), String> {
        let service = self
            .providing(capability)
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
