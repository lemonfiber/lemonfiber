//! What a plugin said about itself when it was installed, kept for as long as it is.
//!
//! Beside what the install decided rather than inside it, because the two are
//! different kinds of fact: where a container is published is a decision this build
//! took, and which hosts a plugin says it will reach is a declaration the plugin made
//! and this build held it to. Both are read off the manifest once, at install, and kept
//! here — because the author's directory may be gone the moment the install is done,
//! and the one read of what each plugin is doing has to answer about this machine
//! rather than about a document.
//!
//! **Every field is defaulted**, so a record written before these were kept reads as a
//! plugin that declared nothing, which is the answer that invents nothing — and says
//! so, rather than being refused.

use std::collections::BTreeSet;

use lemonfiber_manifest::container::choices::Needs;
use lemonfiber_manifest::container::trying::{Request, Tried};
use lemonfiber_plugin::Manifest;
use serde::{Deserialize, Serialize};

use super::stating::Overriding;

/// One credential a plugin says it will hold, without a value and with no place for one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginSecret")]
pub struct Secret {
    /// What the value is, within the plugin.
    pub id: String,
    /// Whose credential it is.
    pub of: String,
    /// What holding it is for.
    pub why: String,
    /// Whether lemonfiber made the value at install.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub minted: bool,
    /// The capability of the plugin's own that a credential crossing to it is needed to fill.
    #[serde(default, rename = "for", skip_serializing_if = "Option::is_none")]
    pub serves: Option<String>,
    /// The variable an earlier release kept its value under in the stack's environment
    /// file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// The values of the plugin's settings under which it is asked for and written.
    #[serde(default, skip_serializing_if = "Needs::is_empty")]
    pub needs: Needs,
    /// Whether only the operator holds the value and the service reading it needs one to
    /// start.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub needed_to_start: bool,
    /// How many seconds a code the operator enters to claim a part holds, where it is
    /// one: asked for only to claim the part, and held no longer than the claim or this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lapses_s: Option<u32>,
    /// Whether a recipe of the plugin's captures the value.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub captured: bool,
    /// The one request that tells whether a value the operator enters is accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tried: Option<Tried>,
}

impl Secret {
    /// Whether only the operator holds the value and nothing waits for it: lemonfiber
    /// neither mints it nor captures it, it is no other service's credential and no code a
    /// part is claimed with, and the service reading it starts without it.
    #[must_use]
    pub const fn optional(&self) -> bool {
        !self.minted
            && !self.captured
            && !self.needed_to_start
            && self.lapses_s.is_none()
            && self.serves.is_none()
    }
}

/// What refusing one host a plugin's recipes reach stops.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginStopping")]
pub struct Stopping {
    /// The host, as the recipes name it.
    pub host: String,
    /// What stops, in its author's words, where the manifest says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// Every recipe step refusing it stops: each calling it, and each depending on one.
    #[serde(default)]
    pub steps: Vec<Stopped>,
}

/// One recipe step refusing a host stops.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginStopped")]
pub struct Stopped {
    /// The recipe's id.
    pub recipe: String,
    /// What the recipe accomplishes, in its author's words.
    pub title: String,
    /// The step's id.
    pub step: String,
}

/// What a plugin declared about itself, as its install read it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginDeclaration")]
pub struct Declaration {
    /// Where its source is published, as the plugin names it.
    #[serde(default)]
    pub upstream: String,
    /// The licence it is distributed under.
    #[serde(default)]
    pub license: String,
    /// Whether anybody reviewed it before it was installed.
    ///
    /// True for a plugin installed by name through a catalogue index whose signature
    /// verified, and false for every install from a source an operator named. Carried
    /// rather than left implicit, because an unreviewed plugin is to be said to be one
    /// for as long as it is installed.
    #[serde(default)]
    pub reviewed: bool,
    /// Every capability it claims, core and its own, in the order it declares them.
    ///
    /// Apart from what its services fill: a claim is what it says it can do and has to
    /// demonstrate, and a capability of its own is claimed without anything asking for
    /// it.
    #[serde(default)]
    pub claims: Vec<String>,
    /// Every bundled setting it declares it may change.
    #[serde(default)]
    pub overrides: Vec<Overriding>,
    /// Every destination a recipe of its could reach that is not one of its own
    /// services: a service of this stack's, or a name outside it.
    ///
    /// Recorded as declared rather than sorted into the two here, because which names
    /// are this stack's is a question about the stack, and the stack a record is read
    /// against is the one on the machine when it is read.
    #[serde(default)]
    pub reaches: Vec<String>,
    /// What refusing each of [`Self::reaches`] stops, in the same order.
    #[serde(default)]
    pub stops: Vec<Stopping>,
    /// Every credential it says it will hold.
    #[serde(default)]
    pub secrets: Vec<Secret>,
}

impl Declaration {
    /// The request that tells whether the value of the secret `id` is accepted: the one it
    /// declares, or the one of the secret it is tried with.
    #[must_use]
    pub fn tried(&self, id: &str) -> Option<&Request> {
        let declared = |id: &str| self.secrets.iter().find(|one| one.id == id)?.tried.as_ref();
        match declared(id)? {
            Tried::Asked(request) => Some(request),
            Tried::With(together) => match declared(&together.with)? {
                Tried::Asked(request) => Some(request),
                Tried::With(_) => None,
            },
        }
    }

    /// The id of every secret an `upstream.json` leaves out while nothing holds it: a code
    /// a part is claimed with, which lapses, a value a recipe captures, which nothing
    /// holds until the recipe has run, and a value only the operator holds until they give
    /// it, the adapter held back until then where it needs it to start. One lemonfiber
    /// mints and another service's credential are never left out.
    #[must_use]
    pub fn awaited(&self) -> BTreeSet<String> {
        self.secrets
            .iter()
            .filter(|secret| {
                secret.lapses_s.is_some()
                    || secret.captured
                    || secret.needed_to_start
                    || secret.optional()
            })
            .map(|secret| secret.id.clone())
            .collect()
    }

    /// What this manifest declares about its plugin.
    #[must_use]
    pub fn of(manifest: &Manifest) -> Self {
        let own = |to: &str| manifest.services.iter().any(|service| service.id == to);
        let captured = |id: &str| {
            manifest
                .recipes
                .iter()
                .flat_map(|recipe| &recipe.steps)
                .flat_map(|step| &step.capture)
                .any(|capture| capture.name == id)
        };
        let mut reaches: Vec<String> = Vec::new();
        for to in manifest.recipes.iter().flat_map(|recipe| {
            recipe
                .steps
                .iter()
                .map(|step| step.call.to.as_str())
                .chain(recipe.pairs.iter().map(|pair| pair.to.as_str()))
        }) {
            if !own(to) && !reaches.iter().any(|held| held == to) {
                reaches.push(to.to_owned());
            }
        }
        Self {
            upstream: manifest.plugin.upstream.clone(),
            license: manifest.plugin.license.clone(),
            reviewed: false,
            claims: manifest
                .claims
                .iter()
                .map(|claim| claim.capability.clone())
                .collect(),
            overrides: super::stating::overrides(manifest),
            stops: reaches
                .iter()
                .map(|host| stopping(manifest, host))
                .collect(),
            reaches,
            secrets: manifest
                .secrets
                .iter()
                .map(|secret| Secret {
                    id: secret.id.clone(),
                    of: secret.of.clone(),
                    why: secret.why.clone(),
                    minted: secret.minted.is(),
                    serves: secret.serves.clone(),
                    was: secret.was.clone(),
                    needs: secret.needs.clone(),
                    needed_to_start: secret.needed_to_start(),
                    lapses_s: secret.lapses_s,
                    captured: captured(&secret.id),
                    tried: secret.tried.clone(),
                })
                .collect(),
        }
    }
}

/// What refusing `host` stops of `manifest`'s recipes, and what its author says of it.
fn stopping(manifest: &Manifest, host: &str) -> Stopping {
    Stopping {
        host: host.to_owned(),
        said: manifest
            .reaches
            .iter()
            .find(|reach| reach.host == host)
            .map(|reach| reach.stops.clone()),
        steps: manifest
            .recipes
            .iter()
            .flat_map(|recipe| {
                lemonfiber_plugin::declined(recipe, &|to| to == host)
                    .into_iter()
                    .map(|step| Stopped {
                        recipe: recipe.id.clone(),
                        title: recipe.title.clone(),
                        step: step.id.clone(),
                    })
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests;
