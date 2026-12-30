//! What survives an install, so nothing later has to read the manifest again.
//!
//! Not [`crate::self_update::installed`], which answers how this binary arrived on the
//! machine. This is the record of what installing somebody else's plugin decided, and it is
//! the only memory of it: the manifest is the author's file and may be edited, moved or
//! deleted the moment the install is done, and a run that re-read it would be answering a
//! question about a document rather than about the machine.
//!
//! **It holds what was decided, never what can be worked out.** The compose profile is the
//! plugin's id with a word in front of it; the address behind a published port is the tier
//! rendered by lemonfiber's own rule; the source of the configuration mount is lemonfiber's
//! own directory named for the service. None of those is here, because a copy of a
//! derivation is free to disagree with the derivation. What is here is the set of facts
//! nothing can recover: which image, pinned to which digest, on which tier, with its own
//! directory mounted where.
//!
//! **Two defaults are resolved on the way in, and one is not.** Where a manifest names no
//! configuration directory the published fallback is written down, because the record says
//! where the directory *is* and a fallback that later moved would make the record disagree
//! with the container. The same goes for the label a service answers on. Which dashboard
//! group a tier belongs to is the stack's answer rather than the format's, so nothing
//! declared is kept as nothing declared.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_contract::capabilities::request::intake;
use lemonfiber_manifest::container::Fields;
use lemonfiber_plugin::{Manifest, Service};
use serde::{Deserialize, Serialize};

mod answering;
mod asking;
mod marked;
mod offering;
mod owing;
mod proved;
mod publishing;
mod reached;
mod spelling;

pub use answering::answering;
use asking::asks;
pub(crate) use asking::implied;
pub use asking::Asking;
pub use marked::{marks, stalled, undetailed, Mark, MarkedProof, Stands};
pub use offering::{Offered, GIVING};
pub use proved::{RequestProof, RunProof};
pub use reached::Reached;
pub use spelling::spelled_alike;

/// One service of an installed plugin, as it was placed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginPlaced")]
pub struct Placed {
    /// The service's id, which is the name its container is written under.
    pub service: String,
    /// The registry path, carrying no pin of its own.
    pub image: String,
    /// The digest that fixes what runs.
    pub digest: String,
    /// The readable name that digest went by when it was installed.
    pub tag: String,
    /// The upstream image and release its image is built on, where its manifest says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built_on: Option<lemonfiber_plugin::BuiltOn>,
    /// Where inside the container its one configuration directory is mounted.
    ///
    /// Resolved rather than optional. The record answers where the directory is, and
    /// a run that re-derived the fallback would answer for a container it did not
    /// write the day that fallback moved.
    pub config_path: String,
    /// Whether the library is mounted for it.
    pub takes_data: bool,
    /// How it is reached, or nothing where it has no listener.
    pub reached: Option<Reached>,
    /// Every core capability this one service fills, which is what makes it a candidate
    /// when the stack asks for one.
    ///
    /// Per service rather than read off the plugin's whole list, because a wiring
    /// reaches a service and not a plugin: of a plugin's two services, the one that
    /// fills a capability is the one an ask for it would reach. Defaulted for a record
    /// written before this was kept, which reads as filling nothing — a service nothing
    /// is wired to, rather than one wired to on a guess.
    #[serde(default)]
    pub provides: Vec<String>,
    /// What it is called, for a reader, which is what its dashboard entry is listed as;
    /// a record written before this was kept lists it by its id.
    #[serde(default)]
    pub name: String,
    /// The line its dashboard entry shows beside it: the one its wiring names, or what
    /// the plugin says it does for the operator.
    #[serde(default)]
    pub description: String,
    /// The icon its dashboard entry shows, where its wiring names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The path it answers over HTTP to say it is up, where its health is asked that way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<String>,
    /// Whether its wiring hid it from the dashboard.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// The port it answers on inside the stack's network, where it declared one.
    #[serde(default)]
    pub listens: Option<u16>,
    /// The port inside its container it speaks its contracts on, where it declared one
    /// apart from where it listens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract: Option<u16>,
    /// The media it files, in the stack manifest's vocabulary, which decides what it
    /// comes to in each service that asks for what it provides; none in an older record.
    #[serde(default)]
    pub media_types: Vec<String>,
    /// Networks an older record named for it. Nothing reads them: each service's place on
    /// the networks is derived with the project, and a record written now holds none.
    #[serde(default)]
    pub networks: Vec<String>,
    /// Each capability contract it answers as an adapter, as its manifest names it:
    /// `capability@major`, or `capability@major.minor` where it declares a minor.
    #[serde(default)]
    pub speaks: Vec<String>,
    /// The service of the same plugin it stands in front of, as an adapter.
    #[serde(default)]
    pub fronts: Option<String>,
    /// Each field of the `upstream.json` lemonfiber writes for it as an adapter, to the
    /// id of the plugin's secret that field holds.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub upstream: BTreeMap<String, String>,
    /// The API it answers the stack's other services in, where it names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native: Option<String>,
    /// The media servers its upstream signs a household in through, where it names any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signs_in_through: Option<Vec<String>>,
    /// The stack's own service it moves in place of, where it names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
    /// The privileged shape lemonfiber writes for it, where it took one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<lemonfiber_plugin::Shape>,
    /// Every capability it asks for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<Asking>,
    /// Its container fields beyond those above.
    #[serde(default, skip_serializing_if = "Fields::is_plain")]
    pub fields: Fields,
    /// Where it reaches outside the machine, where it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reaches: Option<String>,
    /// What it asks for there, where it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks_for: Option<String>,
    /// The memory it expects to need, in MiB, where its manifest declares it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_mib: Option<u32>,
    /// The digest of the starting files kept for its run proofs, where it has any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starting: Option<String>,
}

impl Placed {
    /// Every capability it asks for: each its record keeps, then each its container fields
    /// ask that none of those already asks.
    #[must_use]
    pub fn asking(&self) -> Vec<Asking> {
        asking::merged(
            self.asks.clone(),
            &self.fields.env,
            self.fields.network.as_ref(),
        )
    }

    /// One service, as installing it settles it.
    fn of(manifest: &Manifest, service: &Service) -> Self {
        let entry = manifest.entry(service);
        Self {
            fields: Fields {
                publish: service.publish.clone(),
                data_ro: service.data_ro,
                config_ro: service.config_ro,
                mount: service.mount.clone(),
                shares_config: service.shares_config.clone(),
                rehearsal: service.rehearsal.clone(),
                joins: service.joins.clone(),
                with: service.with.clone(),
                accounts_in: service.accounts_in.clone(),
                pictures: service.pictures.clone(),
                checked: service
                    .health
                    .as_ref()
                    .and_then(|health| health.checking().checked()),
                rebuilt: service.rebuilt.clone(),
                tmpfs: service.tmpfs.clone(),
                env: service.env.clone(),
                user_mode: service.user_mode.clone(),
                posture: service.posture,
                mem_limit_mib: service.mem_limit_mib,
                network: service.network.clone(),
                egress: service.egress.clone(),
                certificate: service.certificate.clone(),
                container_hostname: service.container_hostname.clone(),
                args: service.args.clone().unwrap_or_default(),
                schedule: service.schedule.clone(),
                metrics: service.metrics.clone(),
            },
            service: service.id.clone(),
            image: service.image.clone(),
            digest: service.digest.clone(),
            tag: service.tag.clone(),
            built_on: service.built_on.clone(),
            config_path: service.configuration().to_owned(),
            takes_data: service.takes_data,
            reached: Reached::of(service, entry),
            provides: service
                .provides
                .iter()
                .filter(|name| lemonfiber_plugin::vocabulary::is_core_name(name))
                .cloned()
                .collect(),
            name: service.name.clone(),
            description: entry.description.to_owned(),
            icon: entry.icon.map(str::to_owned),
            hidden: entry.hidden,
            health: service
                .health
                .as_ref()
                .filter(|health| health.kind == lemonfiber_plugin::HealthKind::Http)
                .and_then(|health| health.path.clone()),
            listens: service.listens,
            contract: service.contract,
            media_types: service.media_types.clone(),
            networks: Vec::new(),
            speaks: service.speaks.clone(),
            upstream: service
                .upstream
                .iter()
                .map(|(field, held)| (field.clone(), held.secret.clone()))
                .collect(),
            fronts: service.fronts.clone(),
            native: service.native.clone(),
            signs_in_through: service.signs_in_through.clone(),
            replaces: service.replaces.clone(),
            shape: service.shape,
            asks: asks(manifest, service),
            reaches: service.reaches.clone(),
            asks_for: service.asks_for.clone(),
            memory_mib: service.memory_mib,
            starting: None,
        }
    }

    /// Whether it answers `capability` at `major` as an adapter, whatever minor it names.
    #[must_use]
    pub fn answers(&self, capability: &str, major: u32) -> bool {
        lemonfiber_contract::speaks(&self.speaks, capability, major)
    }

    /// What it is called in front of an operator: the name it was installed with, or its
    /// id where the record was written before names were kept.
    #[must_use]
    pub fn called(&self) -> &str {
        if self.name.is_empty() {
            &self.service
        } else {
            &self.name
        }
    }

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

/// One plugin's install, as it was decided.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginInstalled")]
pub struct Installed {
    /// The plugin's id: the name it is installed and journalled under.
    pub plugin: String,
    /// The plugin's own content version, as it stood when it was installed.
    pub version: String,
    /// What the plugin calls itself, for a person to read.
    ///
    /// Absent on a record written before it was kept, and never filled in from the id:
    /// a name is the author's, and one made up here would be lemonfiber's.
    #[serde(default)]
    pub name: Option<String>,
    /// What it does for the operator, in its author's words. Absent alike.
    #[serde(default)]
    pub description: Option<String>,
    /// What was placed, one entry per service the plugin declares.
    pub services: Vec<Placed>,
    /// The forms its manifest names its services join.
    ///
    /// Empty on a record written before they were kept, which joins every form, as such a
    /// plugin always ran.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<String>,
    /// Every core capability its services fill, as the install settled them, core names
    /// only, which is what a removal reads to say what would go unfilled. Defaulted for a
    /// register written before the field existed, which reads as filling nothing.
    #[serde(default)]
    pub provides: Vec<String>,
    /// Every row it adds to a register lemonfiber already runs, as the install settled
    /// them, so the doctor reads them off this record rather than off the plugin's files.
    /// Defaulted for a register written before this field existed.
    #[serde(default)]
    pub contributions: Vec<lemonfiber_plugin::Contribution>,
    /// Every proof it declares that runs the image's own program.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub run_proofs: Vec<RunProof>,
    /// Every proof it declares that asks one of its services a question.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub request_proofs: Vec<RequestProof>,
    /// Each of its proofs, by its id, asked of a service an install or an update held back:
    /// owed until an act that starts that service asks it and it holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owed: Vec<String>,
    /// Each mark a proof owed one of its services that did not hold left on that service.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marked: Vec<Mark>,
    /// What the plugin declared about itself: where it is published, whether it was
    /// reviewed, what it claims, what it may change, where it may reach and what it
    /// will hold.
    #[serde(default)]
    pub declared: super::declared::Declaration,
    /// Every recipe it declares: each call in order with the adapter it reaches through,
    /// and every value that could leave for somewhere else.
    ///
    /// Empty for a plugin that declares none and for a record written before these were
    /// kept, so a list is always there to read.
    #[serde(default)]
    pub recipes: Vec<super::recipes::Recipe>,
    /// The source it was installed from, as the operator named it.
    ///
    /// Empty for a record written before this was kept. A rehearsal's account carries
    /// the source it was asked about, because that is what it would record.
    #[serde(default)]
    pub from: String,
    /// The commit it was installed at, where it came from a git source.
    ///
    /// The one commit the revision named at install resolved to, so what was installed
    /// can be told from whatever that source serves now. Empty for a plugin installed
    /// from a directory, which has no revision to name, and for a record written before
    /// this was kept.
    #[serde(default)]
    pub revision: String,
    /// What signed it: the key the catalogue index it was resolved through verified
    /// against, named with its fingerprint; empty where nothing signed it.
    #[serde(default)]
    pub signed: String,
    /// What each image it pins was vouched for when it was installed: signed by a named
    /// key, or unproven and why. Empty where the record carries none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<super::provenance::Vouch>,
    /// The SHA-256 of the manifest it was installed from, in lower-case hexadecimal.
    #[serde(default)]
    pub manifest: String,
    /// The digest of the plugin's tree it was installed from, `sha256:<hex>`; empty
    /// where the tree could not be read whole, or the record predates it.
    #[serde(default)]
    pub tree: String,
    /// When it was installed, as the record stamps every change: whole seconds since
    /// the epoch.
    ///
    /// The install's own stamp, the one its changes are journalled under, so the
    /// listing and the history name the same moment. Absent where the record predates
    /// it, and on an offer's account of what installing would record, which is not yet
    /// stamped.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::instant::kept_option"
    )]
    pub installed_at: Option<crate::instant::Instant>,
    /// Each credential of another service the operator granted it, as a third-party plugin.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub granted: Vec<super::granted::Grant>,
    /// Each credential of another service the operator declined to grant it, which waits
    /// on the credentials read until it is granted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declined: Vec<super::granted::Grant>,
}

impl Installed {
    /// The id of each of its services that an adapter of its speaking `request.intake@1` fronts.
    #[must_use]
    pub(crate) fn requested(&self) -> BTreeSet<&str> {
        self.services
            .iter()
            .filter(|placed| placed.answers(intake::CAPABILITY, intake::MAJOR))
            .filter_map(|placed| placed.fronts.as_deref())
            .collect()
    }

    /// The id of each code `placed`, one of its services, is claimed with, or is handed to
    /// claim the service it fronts with.
    #[must_use]
    pub(crate) fn codes(&self, placed: &Placed) -> BTreeSet<String> {
        let handed = |one: &Placed, id: &str| one.upstream.values().any(|handed| handed == id);
        self.declared
            .secrets
            .iter()
            .filter(|secret| secret.lapses_s.is_some())
            .filter(|secret| {
                handed(placed, &secret.id)
                    || self.services.iter().any(|one| {
                        one.fronts.as_deref() == Some(placed.service.as_str())
                            && handed(one, &secret.id)
                    })
            })
            .map(|secret| secret.id.clone())
            .collect()
    }

    /// The service of this plugin `speaker` answers its contracts for: the one it
    /// `fronts`, or itself where it fronts none.
    #[must_use]
    pub fn upstream_of<'a>(&'a self, speaker: &'a Placed) -> Option<&'a Placed> {
        match speaker.fronts.as_deref() {
            None => Some(speaker),
            Some(fronted) => self.services.iter().find(|one| one.service == fronted),
        }
    }

    /// The service of this plugin a speaker of `proxy.front` answers for: the proxy it
    /// brings, where it brings one.
    #[must_use]
    pub fn proxy(&self) -> Option<&Placed> {
        let speaker = self.services.iter().find(|one| {
            one.provides.iter().any(|provided| {
                provided == lemonfiber_contract::capabilities::proxy::front::CAPABILITY
            })
        })?;
        self.upstream_of(speaker)
    }

    /// What installing this manifest would settle.
    ///
    /// A function of the manifest alone, so every decision it takes can be put in
    /// front of a test without a directory, a container engine or a stack.
    ///
    /// **Which service each contributed row asks is settled here and written down.**
    /// The rule for it is the manifest's — a row that names none asks the plugin's
    /// one service, and a plugin with several leaves it unsettled — and the manifest
    /// is the only place that rule can be applied, because it is the only place both
    /// the row and the service list exist. Applying it again later against this
    /// record would be a second answer to a question already answered.
    #[must_use]
    pub fn of(manifest: &Manifest) -> Self {
        Self {
            granted: Vec::new(),
            declined: Vec::new(),
            plugin: manifest.plugin.id.clone(),
            version: manifest.plugin.version.clone(),
            name: Some(manifest.plugin.name.clone()),
            description: Some(manifest.plugin.description.clone()),
            services: manifest
                .services
                .iter()
                .map(|service| Placed::of(manifest, service))
                .collect(),
            forms: manifest.plugin.forms.clone(),
            provides: filled(manifest),
            contributions: manifest
                .contributions
                .iter()
                .map(|entry| lemonfiber_plugin::Contribution {
                    service: manifest
                        .asks(entry.service.as_deref())
                        .map(|service| service.id.clone()),
                    ..entry.clone()
                })
                .collect(),
            run_proofs: proved::run_proofs(manifest),
            request_proofs: proved::request_proofs(manifest),
            owed: Vec::new(),
            marked: Vec::new(),
            declared: super::declared::Declaration::of(manifest),
            recipes: super::recipes::declared(manifest),
            from: String::new(),
            revision: String::new(),
            signed: String::new(),
            images: Vec::new(),
            manifest: String::new(),
            tree: String::new(),
            installed_at: None,
        }
    }

    /// The same record, as installed from this source at this moment.
    ///
    /// Apart from [`Self::of`], which is a function of the manifest alone and stays
    /// one: where it came from and when are facts about this machine, known only to the
    /// run that installs it.
    #[must_use]
    pub fn installed(self, from: &std::path::Path, at: crate::instant::Instant) -> Self {
        Self {
            from: from.display().to_string(),
            installed_at: Some(at),
            ..self
        }
    }

    /// The same record, with the adapter of every recipe call to one of the stack's own
    /// services, `installed` beside it.
    #[must_use]
    pub fn reaching(self, installed: &[Self]) -> Self {
        Self {
            recipes: super::recipes::reaching(self.recipes, installed),
            ..self
        }
    }

    /// The same record, as installed from a git source at one commit.
    #[must_use]
    pub fn fetched(self, from: &str, revision: &str) -> Self {
        Self {
            from: from.to_owned(),
            revision: revision.to_owned(),
            ..self
        }
    }

    /// The same record, as resolved through a catalogue index this key signed: reviewed,
    /// and carrying what signed it.
    #[must_use]
    pub fn vouched(self, signed: &str) -> Self {
        Self {
            signed: signed.to_owned(),
            declared: super::declared::Declaration {
                reviewed: true,
                ..self.declared
            },
            ..self
        }
    }
}

/// Every core capability a manifest's services fill, in declaration order and once
/// each.
///
/// Read off `provides` rather than off the claim blocks, because `provides` is what the
/// wiring asks against — a claim is the evidence for one and the two are held together
/// when the manifest is read. Namespaced names are left out: nothing asks for one, so
/// nothing can be left without it.
fn filled(manifest: &Manifest) -> Vec<String> {
    let mut named: Vec<String> = Vec::new();
    for capability in manifest
        .services
        .iter()
        .flat_map(|service| service.provides.iter())
        .filter(|name| lemonfiber_plugin::vocabulary::is_core_name(name))
    {
        if !named.iter().any(|held| held == capability) {
            named.push(capability.clone());
        }
    }
    named
}

#[cfg(test)]
mod tests;
