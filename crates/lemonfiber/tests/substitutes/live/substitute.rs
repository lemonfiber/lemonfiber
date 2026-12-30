//! A substitute standing in for the bundle's choice of a capability, as an operator puts
//! one in its place: the core's own settings it needs set first, installed from what this
//! build offers, or from its checkout where the bundle neither ships nor offers it, after
//! the plugin it stands in for where no form installed that one, chosen to fill the
//! capability, granted each credential it then waits for, given the settings it is asked
//! with, and each secret it waits for entered.

use std::path::PathBuf;

use lemonfiber_manifest::container::NAMESPACED;

use super::core::{strings_under, Core, Ran, WITHHELD};

/// What every download capability is named under.
const DOWNLOADS: &str = "download.";

/// The capability a VPN guard fills, and the shape its service takes.
const GUARDING: &str = "network.egress-guard";
const EGRESS: &str = "egress-guard";

/// Why the arm chooses the substitute, as the choice records it.
const BECAUSE: &str = "the substitutes arm proves it stands in";

/// Where a settings change says whether it was made.
const APPLIED: &str = "/data/change/applied";

/// Where the credentials reading lists each grant held and each one waiting.
const GRANTS: &str = "/data/grants";

/// The state of a grant no answer has given yet.
const WAITING: &str = "waiting";

/// A substitute put in place of the bundle's choice, debugged with each setting's and each
/// secret's value withheld.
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
    /// Each of the core's own settings set before it is put in place, as `config set`
    /// names it, with its value.
    pub configured: Vec<(String, String)>,
    /// Each secret of its plugin it waits for that only the operator holds, by its id
    /// among the plugin's secrets, with the value entered for it.
    pub secrets: Vec<(String, String)>,
    /// Whether the plugin it stands in for is installed before it where the stack's own
    /// forms did not install it: not where that plugin would only wait for what nobody
    /// gives it.
    pub after_what_it_stands_in_for: bool,
    /// Whether it is chosen to fill its capability: not where it is the bundle's own filler,
    /// which fills it once installed and is put in force by starting the stack again.
    pub chosen: bool,
}

impl std::fmt::Debug for Substitution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let withheld = |named: &[(String, String)]| -> Vec<(String, &'static str)> {
            named
                .iter()
                .map(|(name, _)| (name.clone(), WITHHELD))
                .collect()
        };
        f.debug_struct("Substitution")
            .field("plugin", &self.plugin)
            .field("capability", &self.capability)
            .field("also", &self.also)
            .field("stands_in_for", &self.stands_in_for)
            .field("settings", &withheld(&self.settings))
            .field("tree", &self.tree)
            .field("imports", &self.imports)
            .field("configured", &self.configured)
            .field("secrets", &withheld(&self.secrets))
            .field(
                "after_what_it_stands_in_for",
                &self.after_what_it_stands_in_for,
            )
            .field("chosen", &self.chosen)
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

    /// Set each of [`Self::configured`], install the plugin it stands in for where
    /// [`Self::after_what_it_stands_in_for`] says and then it, each where the stack's own
    /// forms did not, choose it for its capability and each of [`Self::also`] or, where it is
    /// not [`Self::chosen`], start the stack again, grant it each
    /// credential it then waits for, and give it what [`Self::given`] gives, each step held
    /// to succeeding. Where it waits for a secret, it is given that before it is chosen: a
    /// choice starts what fills the capability, and a service held back for a value cannot
    /// answer until it has it.
    ///
    /// # Errors
    ///
    /// The first step that did not, with what was said.
    pub fn made(&self, core: &Core) -> Result<(), String> {
        for (setting, value) in &self.configured {
            held(
                &core.run(&["config", "set", setting, value, "--confirm"], ""),
                setting,
            )?;
        }
        let installed = strings_under(&core.run(&["plugin", "installed"], "").said, "plugin");
        let from = self
            .tree
            .as_ref()
            .map_or_else(|| self.plugin.clone(), |tree| tree.display().to_string());
        let before = self
            .after_what_it_stands_in_for
            .then_some((&self.stands_in_for, &self.stands_in_for));
        for (plugin, source) in before.into_iter().chain([(&self.plugin, &from)]) {
            if !installed.contains(plugin) {
                self.warned(core, &["plugin", "install", source], "unclosed")?;
                held(
                    &core.approved_installs(&["plugin", "install", source]),
                    &format!("installing {plugin}"),
                )?;
            }
        }
        let waiting = !self.secrets.is_empty();
        if waiting {
            self.given(core)?;
        }
        if self.chosen {
            for capability in std::iter::once(&self.capability).chain(&self.also) {
                self.chosen_for(core, capability)?;
            }
        } else {
            held(&core.approved_installs(&["up"]), "starting the stack again")?;
        }
        self.granted_what_it_waits_for(core)?;
        if !waiting {
            self.given(core)?;
        }
        Ok(())
    }

    /// Where it is a VPN guard, the reading `args` makes held to saying under `key`, before
    /// anything is agreed to, that its network is not closed from its first moment, exactly
    /// where its manifest does not say where it reads its last rules.
    ///
    /// # Errors
    ///
    /// Where the reading does not read, or says it where it should not or not where it should.
    fn warned(&self, core: &Core, args: &[&str], key: &str) -> Result<(), String> {
        let guards: Vec<toml::Value> = self
            .services()
            .into_iter()
            .filter(|one| one.get("shape").and_then(toml::Value::as_str) == Some(EGRESS))
            .collect();
        if self.capability != GUARDING || guards.is_empty() {
            return Ok(());
        }
        let closed = guards.iter().all(|one| one.get("last_rules").is_some());
        let read = core.run(args, "");
        held(&read, "the reading before the yes")?;
        if (sentences(&read.said, key) == 0) == closed {
            Ok(())
        } else {
            Err(format!("closed: {closed}, and it said:\n{}", read.printed))
        }
    }

    /// Give it its settings and enter each of [`Self::secrets`], each step held to
    /// succeeding.
    ///
    /// # Errors
    ///
    /// The first step that did not, with what was said.
    fn given(&self, core: &Core) -> Result<(), String> {
        for (setting, value) in &self.settings {
            let set = core.agreed(&["settings", "set", &format!("{setting}={value}")]);
            held(&set, setting)?;
            if set.said.pointer(APPLIED) != Some(&serde_json::Value::Bool(true)) {
                return Err(format!("{setting} was not applied:\n{}", set.printed));
            }
        }
        for (secret, value) in &self.secrets {
            let named = format!("{}{NAMESPACED}{secret}", self.plugin);
            held(
                &core.withholding(
                    &["settings", "secret", &named],
                    &format!("{value}\n"),
                    &[value.as_str()],
                ),
                &named,
            )?;
        }
        Ok(())
    }

    /// Every credential its plugin waits for a grant of once it is chosen, granted as an
    /// operator answers the cure the seed would name.
    ///
    /// # Errors
    ///
    /// The first grant that does not succeed.
    fn granted_what_it_waits_for(&self, core: &Core) -> Result<(), String> {
        let read = core.run(&["credentials"], "");
        held(&read, "reading the credentials")?;
        let waiting: Vec<String> = read
            .said
            .pointer(GRANTS)
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter(|grant| {
                grant.get("plugin").and_then(serde_json::Value::as_str)
                    == Some(self.plugin.as_str())
                    && grant.get("state").and_then(serde_json::Value::as_str) == Some(WAITING)
            })
            .filter_map(|grant| grant.get("credential").and_then(serde_json::Value::as_str))
            .map(str::to_owned)
            .collect();
        for credential in waiting {
            held(
                &core.agreed(&["credentials", "grant", &self.plugin, &credential]),
                &format!("granting {credential}"),
            )?;
        }
        Ok(())
    }

    /// Every service its plugin declares, as the checkout it is installed from or the
    /// bundle's copy of it declares them.
    #[must_use]
    pub fn services(&self) -> Vec<toml::Value> {
        self.tree.as_ref().map_or_else(
            || super::services_of(&self.plugin),
            |tree| super::services_in(tree),
        )
    }

    /// It chosen to fill `capability`, by the service of it that provides it.
    ///
    /// # Errors
    ///
    /// Where none of its services provides it, or the choice does not succeed.
    fn chosen_for(&self, core: &Core, capability: &str) -> Result<(), String> {
        let service = super::provider(&self.services(), capability)
            .ok_or_else(|| format!("no service of {} provides {capability}", self.plugin))?;
        self.warned(
            core,
            &["wiring", "fill", capability, &service],
            "guarded_alone",
        )?;
        held(
            &core.agreed(&["wiring", "fill", capability, &service, "--reason", BECAUSE]),
            "the choice",
        )
    }
}

/// Every sentence `said` holds under `key`, alone or in a list.
fn sentences(said: &serde_json::Value, key: &str) -> usize {
    match said {
        serde_json::Value::Object(fields) => fields
            .iter()
            .map(|(name, value)| match value {
                serde_json::Value::String(_) if name == key => 1,
                serde_json::Value::Array(all) if name == key => all.len(),
                _ => sentences(value, key),
            })
            .sum(),
        serde_json::Value::Array(all) => all.iter().map(|one| sentences(one, key)).sum(),
        _ => 0,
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
