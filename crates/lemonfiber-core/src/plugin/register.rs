//! Every plugin this machine has installed, as one record kept beside the settings.
//!
//! Apart from what one plugin's record holds, in [`super::installed`], because the two
//! answer different questions: that one is what installing a plugin settled, and this
//! is the file the machine reads back to know which plugins it has — where a record
//! that will not read is a refusal rather than an empty answer.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::installed::Installed;

/// Why a register could not be read.
///
/// Two ways, and neither of them is *there is no file*. No file, an empty file and a
/// machine that has never installed anything are one answer — an empty register — and
/// that answer is not a fault. These two are: a file that is there and will not parse,
/// and one that parses and says two different things about the same plugin.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Unreadable {
    /// The record is there and this build cannot read it.
    #[error("the record of installed plugins could not be read: {0}")]
    Damaged(String),

    /// The record names one plugin twice.
    #[error("the record of installed plugins holds {0} twice, so what is installed under that name cannot be said")]
    Twice(String),
}

/// Why a plugin could not be recorded as installed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{plugin} is already installed, at version {version}")]
pub struct Already {
    /// Which plugin the record already holds.
    pub plugin: String,
    /// The version it holds for it.
    pub version: String,
    /// The source it was installed from, as the operator named it then. Empty for a
    /// record written before sources were kept.
    pub from: String,
}

/// Every plugin this machine has installed.
///
/// Kept in one file beside the settings rather than one file per plugin: what an
/// operator asks is *what is installed*, a directory answers that only by being
/// listed, and a half-written directory has no shape a read can refuse.
///
/// The order is the plugins' own ids, so the file reads the same twice and a diff of
/// it says what changed rather than where something was appended.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Register {
    /// One record per installed plugin.
    #[serde(default)]
    installed: Vec<Installed>,
}

/// `written` without the adapters an older record named: each installed plugin's
/// `adapters`, each of its services' `api`, and each of its recipe steps' `adapter`. No
/// service or step names one now, and a record this build writes holds none.
fn forget_adapters(written: &mut serde_json::Value) {
    let installed = written
        .get_mut("installed")
        .and_then(serde_json::Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_object_mut);
    for plugin in installed {
        plugin.remove("adapters");
        let services = plugin
            .get_mut("services")
            .and_then(serde_json::Value::as_array_mut)
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_object_mut);
        for service in services {
            service.remove("api");
        }
        let steps = plugin
            .get_mut("recipes")
            .and_then(serde_json::Value::as_array_mut)
            .into_iter()
            .flatten()
            .filter_map(|recipe| recipe.get_mut("steps"))
            .filter_map(serde_json::Value::as_array_mut)
            .flatten()
            .filter_map(serde_json::Value::as_object_mut);
        for step in steps {
            step.remove("adapter");
        }
    }
}

impl Register {
    /// Nothing installed.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            installed: Vec::new(),
        }
    }

    /// What the record holds, or why it cannot be said.
    ///
    /// **A damaged record is refused rather than read as empty**, which is where this
    /// parts company with every other small record beside the settings. Those hold an
    /// answer that can be given again: a forgotten preference is asked for a second
    /// time, and the cost is a question. This one is the only memory that a stranger's
    /// service is on this machine at all — reading it as empty would report a stack
    /// with a plugin in it as a stack with none, and every later reading of what is
    /// installed, what is overridden and what a removal would put back would be
    /// confidently wrong.
    ///
    /// # Errors
    ///
    /// [`Unreadable`] where the text is not a register this build can read, or names
    /// one plugin twice.
    pub fn parse(text: &str) -> Result<Self, Unreadable> {
        if text.trim().is_empty() {
            return Ok(Self::empty());
        }
        let mut written: serde_json::Value =
            serde_json::from_str(text).map_err(|why| Unreadable::Damaged(why.to_string()))?;
        forget_adapters(&mut written);
        let read: Self =
            serde_json::from_value(written).map_err(|why| Unreadable::Damaged(why.to_string()))?;
        read.once_each()?;
        read.as_written()?;
        Ok(read)
    }

    /// Whether every value the record carries is one this build would have written.
    ///
    /// Each of them is written again, into the project, a proxy stanza and a
    /// dashboard entry, every time the plugin's files are derived — and the reader
    /// that held them to the format ran once, on a manifest, long before. So a record
    /// is held on the way in to the same definitions the reader used: a service name
    /// that is one label, a registry path, a digest, mounts the model allows, a hostname
    /// that is one label, and prose nothing downstream expands.
    /// A record that fails is one this build did not write, and it is refused rather
    /// than acted on.
    fn as_written(&self) -> Result<(), Unreadable> {
        use lemonfiber_plugin::refusing::carried::{
            is_digest, is_icon, is_label, is_plugin_id, is_reference, is_route, substituted,
        };
        let refused = |what: String| {
            Err(Unreadable::Damaged(format!(
                "it holds {what} this build would not have written"
            )))
        };
        for one in &self.installed {
            let plugin = one.plugin.as_str();
            if !is_plugin_id(plugin) {
                return refused(format!("a plugin id, {plugin:?},"));
            }
            for placed in &one.services {
                let hostname = placed
                    .reached
                    .as_ref()
                    .and_then(|reached| reached.hostname());
                let group = placed.reached.as_ref().and_then(|reached| reached.group());
                let written = is_label(&placed.service)
                    && is_reference(&placed.image)
                    && is_digest(&placed.digest)
                    && super::container::sound(placed)
                    && hostname.is_none_or(is_label)
                    && placed.icon.as_deref().is_none_or(is_icon)
                    && placed.health.as_deref().is_none_or(is_route)
                    && [
                        Some(placed.name.as_str()),
                        Some(placed.description.as_str()),
                        group,
                    ]
                    .into_iter()
                    .flatten()
                    .all(|prose| substituted(prose).is_none());
                if !written {
                    return refused(format!(
                        "{plugin}'s service {:?} with a value",
                        placed.service
                    ));
                }
            }
        }
        Ok(())
    }

    /// Whether any plugin appears twice.
    ///
    /// Checked on the way in rather than trusted to the writer. The id is the name a
    /// plugin is installed and journalled under, so two records for one name is two
    /// answers to *what is installed as this* — and a reader taking the first would
    /// silently prefer whichever was written earlier.
    fn once_each(&self) -> Result<(), Unreadable> {
        let mut seen: Vec<&str> = Vec::new();
        for one in &self.installed {
            if seen.contains(&one.plugin.as_str()) {
                return Err(Unreadable::Twice(one.plugin.clone()));
            }
            seen.push(&one.plugin);
        }
        Ok(())
    }

    /// As it is kept: sorted by plugin id, one trailing newline.
    ///
    /// `None` only where it will not serialise, which strings and numbers cannot.
    #[must_use]
    pub fn to_json(&self) -> Option<String> {
        serde_json::to_string_pretty(self)
            .ok()
            .map(|text| text + "\n")
    }

    /// What is installed, in the order the record keeps them.
    #[must_use]
    pub fn installed(&self) -> &[Installed] {
        &self.installed
    }

    /// What is recorded for this plugin, where anything is.
    #[must_use]
    pub fn holds(&self, plugin: &str) -> Option<&Installed> {
        self.installed.iter().find(|one| one.plugin == plugin)
    }

    /// Record an install, keeping the order the file is read back in.
    ///
    /// # Errors
    ///
    /// [`Already`] where this plugin is recorded. An install over an install is an
    /// update, which reverses one set of changes and applies another; treating it as
    /// a write would leave the record describing the new version and the machine
    /// carrying both.
    pub fn record(&mut self, one: Installed) -> Result<(), Already> {
        if let Some(held) = self.holds(&one.plugin) {
            return Err(Already {
                plugin: held.plugin.clone(),
                version: held.version.clone(),
                from: held.from.clone(),
            });
        }
        self.place(one);
        Ok(())
    }

    /// Record `one` in place of whatever is recorded for its plugin, keeping the order the
    /// file is read back in.
    pub fn replace(&mut self, one: Installed) {
        self.forget(&one.plugin);
        self.place(one);
    }

    /// Put `one`, whose plugin nothing is recorded for, where the order has it.
    fn place(&mut self, one: Installed) {
        let at = self
            .installed
            .partition_point(|held| held.plugin < one.plugin);
        self.installed.insert(at, one);
    }

    /// Take a plugin out of the record.
    ///
    /// Silent about a name it does not hold, because the caller has already refused
    /// that case by name and a second refusal here would be a second answer to a
    /// question already settled. What this promises is the state afterwards: whatever
    /// it held about that plugin, it holds nothing now.
    pub fn forget(&mut self, plugin: &str) {
        self.installed.retain(|one| one.plugin != plugin);
    }

    /// Change `plugin`'s record by `change`; a plugin the record does not hold changes
    /// nothing.
    pub fn changing(&mut self, plugin: &str, change: impl FnOnce(&mut Installed)) {
        if let Some(one) = self.installed.iter_mut().find(|one| one.plugin == plugin) {
            change(one);
        }
    }

    /// Give `plugin` the grant `grant` where it holds none of that credential of that
    /// service, or end the grant it holds where `give` is false and it is the one approved
    /// when `grant` was, answering whether the record changed. A grant given takes the
    /// place of the decline of the same credential the record keeps.
    ///
    /// A plugin the record does not hold changes nothing: the grant goes with its install,
    /// and an install taken away took its grants with it. Ending only the grant approved at
    /// `grant.at` keeps a reversal of one approval from taking away a later one.
    pub fn regrant(&mut self, plugin: &str, grant: &super::Grant, give: bool) -> bool {
        let Some(one) = self.installed.iter_mut().find(|one| one.plugin == plugin) else {
            return false;
        };
        let before = one.granted.len();
        if give {
            if one.granted.iter().any(|held| held.alike(grant)) {
                return false;
            }
            one.granted.push(grant.clone());
            one.granted.sort_by(|one, other| {
                (&one.credential, &one.owner, &one.asks).cmp(&(
                    &other.credential,
                    &other.owner,
                    &other.asks,
                ))
            });
            one.declined.retain(|declined| !declined.alike(grant));
        } else {
            one.granted
                .retain(|held| !held.alike(grant) || held.at != grant.at);
        }
        one.granted.len() != before
    }

    /// Name every grant of the credential held as `was` by `now`, answering whether the
    /// record changed.
    pub fn regranted_as(&mut self, was: &str, now: &str) -> bool {
        let mut changed = false;
        for grant in self
            .installed
            .iter_mut()
            .flat_map(|one| one.granted.iter_mut())
            .filter(|grant| grant.credential == was)
        {
            now.clone_into(&mut grant.credential);
            changed = true;
        }
        changed
    }
}
