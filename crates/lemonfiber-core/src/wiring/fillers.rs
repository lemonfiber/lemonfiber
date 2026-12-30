//! Who answers each of the stack's asks, in the terms something reaching it needs.
//!
//! The settlement above says *which* service fills an ask. Everything that then acts
//! on the answer — telling a curator about a download client, publishing a key, reading
//! what a filler holds — needs more than the name: where the filler answers beside the
//! others, which of lemonfiber's adapters it speaks, and where its credential is kept.
//! This is the one place that is worked out, for the stack's services and every
//! installed plugin's alike, so a plugin standing in for a bundled service is reached on
//! exactly the terms the service it replaced was.
//!
//! **Where a service answers is what it declares.** Its host is its own id on the
//! stack's network, except where it shares the network of a service granted the tunnel's
//! kernel capability: then the tunnel is the host, because that is whose address the
//! traffic goes to. The port is the one it says it listens on inside the network, never
//! the one it publishes on the host and never one this build's source names.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use lemonfiber_manifest::{ApiKind, Manifest};

use crate::config::credentials::Ordinals;
use crate::origin::Origin;
use crate::plugin::Installed;
use made::{brought, bundled};
use naming::keeps_the_stacks_names;

pub use super::handing::{crosses, granted, Holder};
use super::{settle_trusting, Chosen, Reaches};

/// Something a contract carries only from a minor on: a field, or what a field may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// The capability whose contract holds it.
    pub capability: &'static str,
    /// The contract's major.
    pub major: u32,
    /// The minor it was added at.
    pub since: u32,
}

/// Where a service answers inside the stack's network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    /// The name the stack's network resolves to it.
    pub host: String,
    /// The port it answers on there.
    pub port: u16,
}

impl Address {
    /// Where a service beside it reaches it over HTTP.
    #[must_use]
    pub fn url(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }

    /// Where a service beside it reaches it over HTTPS, at its encrypted port `port`.
    #[must_use]
    pub fn encrypted_at(&self, port: u16) -> String {
        format!("https://{}:{port}", self.host)
    }
}

/// One service on this machine, the stack's or a plugin's, as whatever reaches it needs
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filler {
    /// The service's id, which is the name its container runs under.
    pub id: String,
    /// What it is called in front of an operator, and in the interface of whatever it
    /// is registered into.
    pub name: String,
    /// Whether this build's stack ships it or a named plugin brought it.
    pub origin: Origin,
    /// Where it answers beside the others, or nothing where it declares no port.
    pub address: Option<Address>,
    /// The port this machine reaches it on, where it publishes one.
    pub published: Option<u16>,
    /// The port inside its container it speaks its contracts on, where it speaks any.
    pub contract: Option<u16>,
    /// The directory its container owns, which its credential file has to stay beneath
    /// when it is read, where the stack has been written to disk.
    ///
    /// Every service's, the stack's own included: whatever runs in a container can write
    /// the directory mounted into it, whoever published the image.
    pub confined_to: Option<std::path::PathBuf>,
    /// Where its configuration directory is mounted inside its container, where its
    /// manifest says: a plugin's service's, and none for the stack's own.
    pub config_at: Option<String>,
    /// The media it files, which decides which of an asker's connections it comes to.
    pub media_types: Vec<String>,
    /// Every capability it says it provides.
    pub provides: Vec<String>,
    /// Every contract it is asked over, each `capability@major` or, where it declares a
    /// minor, `capability@major.minor`.
    pub contracts: Vec<String>,
    /// Whether the plugin that brought it is one this build embeds as first-party.
    pub first_party: bool,
    /// Each credential the operator granted the plugin that brought it: the setting it is
    /// held under, and whose credential it is.
    pub granted: Vec<(String, crate::plugin::Owner)>,
    /// The secret lemonfiber minted as its credential, by the name the secret store holds it
    /// under, where its plugin declares one.
    pub minted: Option<String>,
    /// The settings of the account an adapter of its plugin signs in to it as, its name and
    /// its password, which open nothing as a key.
    pub account: Vec<String>,
    /// The majors of its image that run here: the first number of the tag it is pinned
    /// by, or nothing where the tag does not open with one.
    pub majors: Vec<u32>,
    /// The service of the same plugin it stands in front of, where it is an adapter.
    pub fronts: Option<String>,
    /// The egress guard it runs inside, which publishes its ports, where it is an adapter
    /// running inside the guard it fronts.
    pub inside: Option<String>,
    /// The sibling of the same plugin it configures as its upstream's rehearsal instance,
    /// where it is an adapter naming one.
    pub rehearsal: Option<String>,
    /// Each part of the credential it hands that service, where it is an adapter, to the
    /// name the secret store holds that part under.
    pub upstream: BTreeMap<String, String>,
    /// Where the accounts that decide who holds it are kept, where its plugin's manifest
    /// names other services that keep them and the stack has been written to disk.
    pub accounts: Option<crate::plugin::Accounts>,
    /// The host outside the stack that holds the accounts it answers for, where its plugin
    /// names one.
    pub accounts_at: Option<String>,
    /// What its plugin states it offers of each contract; empty where it states nothing.
    pub stated: lemonfiber_contract::Offers,
    /// The API it answers the stack's other services in, where it names one.
    pub native: Option<String>,
    /// The id of the stack's service it runs in the place of, where it does.
    pub replaces: Option<String>,
    /// The capability whose filler's network it runs inside, where it takes `network.via`.
    pub via: Option<String>,
    /// Whether it runs inside the fence that refuses every private address.
    pub fenced: bool,
    /// The moment the plugin that brought it was installed or updated, as the record of
    /// what is installed holds it: none for the stack's own, and where the record holds
    /// none.
    pub installed_at: Option<crate::instant::Instant>,
}

impl Filler {
    /// Whether it is a part's service taking the place of the stack's service of its own
    /// id, which keeps that service's names and links.
    #[must_use]
    pub fn stands_in(&self) -> bool {
        self.replaces.as_deref() == Some(self.id.as_str())
    }

    /// The API it answers in, where it declares one as its `native`.
    #[must_use]
    pub fn talks_in(&self) -> Option<ApiKind> {
        self.native.as_deref().and_then(ApiKind::named)
    }

    /// Who holds what it holds, as a credential crossing to or from it is judged.
    #[must_use]
    pub fn holder(&self) -> Holder<'_> {
        match &self.origin {
            Origin::Bundled => Holder::Stack,
            Origin::Plugin { named } if self.first_party => Holder::FirstParty(named),
            Origin::Plugin { named } => Holder::ThirdParty(named),
            _ => Holder::Nobody,
        }
    }

    /// The plugin that brought it, or nothing where the stack ships it.
    #[must_use]
    pub fn brought_by(&self) -> Option<&str> {
        match &self.origin {
            Origin::Plugin { named } => Some(named),
            _ => None,
        }
    }

    /// Whether it is asked over `capability`'s contract at `major`.
    #[must_use]
    pub fn contracted(&self, capability: &str, major: u32) -> bool {
        lemonfiber_contract::speaks(&self.contracts, capability, major)
    }

    /// The minor it declares for `capability` at `major`, `0` where it names none; none
    /// where it is not asked over that contract.
    fn declares(&self, capability: &str, major: u32) -> Option<u32> {
        lemonfiber_contract::declared_minor(&self.contracts, capability, major)
    }

    /// Whether it takes `field`: it is asked over that contract, and declares a minor that
    /// holds it.
    #[must_use]
    pub fn takes(&self, field: &Field) -> bool {
        self.declares(field.capability, field.major)
            .is_some_and(|minor| minor >= field.since)
    }

    /// Whether it is asked over the contract of `field` at a minor from before it.
    #[must_use]
    pub fn predates(&self, field: &Field) -> bool {
        self.contracted(field.capability, field.major) && !self.takes(field)
    }

    /// Whether its plugin states that it offers `operation`. One that states nothing offers
    /// nothing, whatever minor it declares.
    #[must_use]
    pub fn offers(&self, operation: &lemonfiber_contract::Named) -> bool {
        self.stated
            .get(&lemonfiber_contract::spoken(
                operation.capability,
                operation.major,
            ))
            .is_some_and(|offered| offered.operations.contains(operation.operation))
    }

    /// Whether it is asked over contracts and its plugin does not state what it offers of them,
    /// which an update of the plugin brings.
    #[must_use]
    pub fn states_nothing(&self) -> bool {
        !self.contracts.is_empty() && self.stated.is_empty()
    }

    /// Whether an update of its plugin may bring `operation`, which it does not offer: where its
    /// plugin states nothing, or declares a minor from before the operation.
    #[must_use]
    pub fn may_gain(&self, operation: &lemonfiber_contract::Named) -> bool {
        self.states_nothing()
            || self
                .declares(operation.capability, operation.major)
                .is_none_or(|minor| minor < operation.since)
    }

    /// The command that updates the plugin that brought it.
    #[must_use]
    pub fn updating(&self) -> String {
        crate::plugin::update_command(self.brought_by().unwrap_or(&self.id))
    }

    /// Why `operation` is not asked of it, which does not offer it.
    #[must_use]
    pub fn unoffered(&self, operation: &lemonfiber_contract::Named) -> String {
        if self.states_nothing() {
            format!(
                "{}'s plugin does not say what it offers, so whether it offers {operation} is not \
                 known until {} has updated it",
                self.name,
                self.updating()
            )
        } else {
            format!("{} does not offer {operation}", self.name)
        }
    }

    /// The settings of the secrets lemonfiber writes into its `upstream.json`, where it is
    /// an adapter whose plugin hands it any.
    #[must_use]
    pub fn upstream_settings(&self) -> Vec<String> {
        self.upstream.values().cloned().collect()
    }
}

/// One of the stack's asks, with every service that answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The service that asks.
    pub by: String,
    /// What it asks for.
    pub capability: String,
    /// The upstream's own API it talks in, where it names one.
    pub native: Option<lemonfiber_manifest::container::Apis>,
    /// Whatever answers, as settled — empty where nothing fills it or a contest stands.
    pub fillers: Vec<Filler>,
}

/// Every service on this machine, and every ask the stack and its plugins make of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fillers {
    /// The stack's services in declaration order, then each plugin's.
    services: Vec<Filler>,
    /// Each ask, the stack's in the order it declares them and then each plugin's.
    asks: Vec<Ask>,
    /// The ordinal each service holds where two would share a credential's name.
    ordinals: Ordinals,
    /// What each of the stack's own services declares it provides and handles, by id,
    /// which a part moved in place of one is named by.
    declared: BTreeMap<String, (Vec<String>, Vec<String>)>,
    /// The service the operator chose for each capability, by id.
    chosen: BTreeMap<String, String>,
    /// Every service the operator's choices take out of its form, by id.
    replaced: BTreeSet<String>,
    /// Every service left to the operator, by id, with each adapter that writes one: named
    /// as ever, and reached by nothing asked of these fillers.
    unmanaged: BTreeSet<String>,
}

#[cfg(test)]
impl Fillers {
    /// The service `id` stating nothing of what it offers.
    pub(crate) fn silenced(&mut self, id: &str) {
        self.services
            .iter_mut()
            .chain(self.asks.iter_mut().flat_map(|ask| ask.fillers.iter_mut()))
            .filter(|filler| filler.id == id)
            .for_each(|filler| filler.stated.clear());
    }
}

impl Fillers {
    /// Every ask the stack and its plugins make, answered against everything installed,
    /// and every service resolved to where it answers.
    ///
    /// `project` is where the stack was written to disk, which is what a credential file
    /// is found beneath; without one every service still has its address and its adapter
    /// and none has a file to read.
    #[must_use]
    pub fn of(
        manifest: &Manifest,
        installed: &[Installed],
        chosen: &Chosen,
        project: Option<&Path>,
    ) -> Self {
        Self::trusting(
            manifest,
            installed,
            chosen,
            project,
            crate::plugin::first_party::TRUSTED,
        )
    }

    /// As [`Self::of`], with `trusted` as the plugins that are first-party.
    #[must_use]
    pub fn trusting(
        manifest: &Manifest,
        installed: &[Installed],
        chosen: &Chosen,
        project: Option<&Path>,
        trusted: &[crate::plugin::first_party::FirstParty],
    ) -> Self {
        let bundled = manifest
            .services
            .iter()
            .map(|service| bundled(service, &manifest.services, project));
        let brought = installed.iter().flat_map(|one| {
            one.services
                .iter()
                .map(move |placed| brought(one, placed, project, trusted))
        });
        let mut services: Vec<Filler> = bundled.chain(brought).collect();
        for one in services
            .iter_mut()
            .filter(|one| one.origin != Origin::Bundled)
        {
            let guard = one
                .via
                .as_deref()
                .and_then(|via| crate::project::placed_at(manifest, installed, chosen, via));
            if let (Some(address), Some(guard)) = (one.address.as_mut(), guard) {
                address.host = guard;
            }
        }
        let stood_in: Vec<String> = services
            .iter()
            .filter(|one| one.stands_in())
            .map(|one| one.id.clone())
            .collect();
        services.retain(|one| !(one.origin == Origin::Bundled && stood_in.contains(&one.id)));
        let asks = settle_trusting(manifest, installed, chosen, trusted)
            .into_iter()
            .filter_map(|wired| match wired.reaches {
                Reaches::Asked {
                    capability,
                    services: answering,
                    native,
                    files: None,
                    ..
                } => Some(Ask {
                    by: wired.by,
                    capability,
                    native,
                    fillers: answering
                        .iter()
                        .filter_map(|id| services.iter().find(|one| one.id == *id).cloned())
                        .collect(),
                }),
                Reaches::Asked { .. } | Reaches::ByName { .. } => None,
            })
            .collect();
        Self {
            services,
            asks,
            ordinals: Ordinals::default(),
            declared: manifest
                .services
                .iter()
                .map(|service| {
                    (
                        service.id.clone(),
                        (service.provides.clone(), service.media_types.clone()),
                    )
                })
                .collect(),
            chosen: chosen
                .choices()
                .map(|(capability, service)| (capability.to_owned(), service.to_owned()))
                .collect(),
            replaced: super::replaced(manifest, installed, chosen)
                .into_iter()
                .collect(),
            unmanaged: BTreeSet::new(),
        }
    }

    /// These fillers with each service of `unmanaged`, by id, left to the operator: it fills
    /// no ask and makes none, and every ask it filled is left unfilled rather than settled
    /// on another service.
    #[must_use]
    pub(crate) fn leaving(mut self, unmanaged: BTreeSet<String>) -> Self {
        self.asks.retain(|ask| !unmanaged.contains(&ask.by));
        for ask in &mut self.asks {
            ask.fillers.retain(|one| !unmanaged.contains(&one.id));
        }
        Self { unmanaged, ..self }
    }

    /// Whether `filler` is left to the operator.
    fn leaves(&self, filler: &Filler) -> bool {
        self.unmanaged.contains(&filler.id)
    }

    /// Every service left to the operator, and each adapter that writes one, the stack's
    /// first, each in the order it is declared.
    pub(crate) fn unmanaged(&self) -> impl Iterator<Item = &Filler> {
        self.services.iter().filter(move |one| self.leaves(one))
    }

    /// The service `adapter` stands in front of, left to the operator or not, or `adapter`
    /// itself where it fronts none: the one an operator knows it by.
    #[must_use]
    pub(crate) fn behind<'a>(&'a self, adapter: &'a Filler) -> &'a Filler {
        self.upstream(adapter).unwrap_or(adapter)
    }

    /// The service of `adapter`'s own plugin it names in `fronts`, left to the operator or
    /// not.
    fn upstream(&self, adapter: &Filler) -> Option<&Filler> {
        let upstream = adapter.fronts.as_deref()?;
        let plugin = adapter.brought_by()?;
        self.services
            .iter()
            .find(|one| one.id == upstream && one.brought_by() == Some(plugin))
    }

    /// The adapter of `upstream`'s own plugin that stands in front of it, left to the
    /// operator or not.
    fn adapter(&self, upstream: &Filler) -> Option<&Filler> {
        let plugin = upstream.brought_by()?;
        self.services.iter().find(|one| {
            one.fronts.as_deref() == Some(upstream.id.as_str()) && one.brought_by() == Some(plugin)
        })
    }

    /// These fillers, with `ordinals` as the ones recorded.
    #[must_use]
    pub(crate) fn numbered(self, ordinals: Ordinals) -> Self {
        Self { ordinals, ..self }
    }

    /// Every ask, the stack's in the order it declares them and then each plugin's.
    #[must_use]
    pub fn asks(&self) -> &[Ask] {
        &self.asks
    }

    /// The service with this id, where there is one on this machine that is not left to the
    /// operator.
    #[must_use]
    pub fn service(&self, id: &str) -> Option<&Filler> {
        self.services().find(|one| one.id == id)
    }

    /// Whether the operator's choices take `filler` out of its form, as
    /// [`super::replaced`] answers: a filler the wiring passed over.
    #[must_use]
    pub fn passed_over(&self, filler: &Filler) -> bool {
        self.replaced.contains(&filler.id)
    }

    /// The upstream `adapter` stands in front of: the service of its own plugin it names
    /// in `fronts`, and nothing where it names none or its plugin brings no such service.
    #[must_use]
    pub fn fronted_by(&self, adapter: &Filler) -> Option<&Filler> {
        self.upstream(adapter).filter(|one| !self.leaves(one))
    }

    /// The stack's proxy: the service the filler of `proxy.front` stands in front of, or
    /// the filler where it fronts none; nothing where nothing fills it.
    #[must_use]
    pub fn proxy(&self) -> Option<&Filler> {
        let (asker, _) =
            self.filling(lemonfiber_contract::capabilities::proxy::front::CAPABILITY)?;
        Some(self.fronted_by(asker).unwrap_or(asker))
    }

    /// The adapter of `upstream`'s own plugin that stands in front of it, where one does.
    #[must_use]
    pub fn fronting(&self, upstream: &Filler) -> Option<&Filler> {
        self.adapter(upstream).filter(|one| !self.leaves(one))
    }

    /// Every service on this machine but those left to the operator, the stack's first,
    /// each in the order it is declared.
    pub fn services(&self) -> impl Iterator<Item = &Filler> {
        self.services.iter().filter(move |one| !self.leaves(one))
    }

    /// The one service filling `capability`, with the service asking for it where one
    /// does: the one the ask settled on, or where nothing asks, the one service here
    /// providing it, or among several the one the operator chose. Nothing where the ask is
    /// contested, where nothing asks and no one service of those providing it is settled on,
    /// or where the one settled on is left to the operator. An ask in an upstream's own API
    /// reaches that upstream rather than what fills the capability, so it settles nothing
    /// here.
    #[must_use]
    pub fn filling(&self, capability: &str) -> Option<(&Filler, Option<&Filler>)> {
        if let Some(ask) = self
            .asks
            .iter()
            .find(|ask| ask.capability == capability && ask.native.is_none())
        {
            let [filler] = ask.fillers.as_slice() else {
                return None;
            };
            return Some((filler, self.service(&ask.by)));
        }
        let providing: Vec<&Filler> = self
            .services
            .iter()
            .filter(|one| one.provides.iter().any(|provided| provided == capability))
            .collect();
        let one = match providing.as_slice() {
            [one] => one,
            several => several
                .iter()
                .find(|one| self.chosen.get(capability) == Some(&one.id))?,
        };
        (!self.leaves(one)).then_some((*one, None))
    }

    /// Every service answering in this API, as its `native` declares, the stack's first.
    pub fn talking(&self, kind: ApiKind) -> impl Iterator<Item = &Filler> {
        self.services()
            .filter(move |one| one.talks_in() == Some(kind))
    }

    /// The setting a credential this service holds is kept under, ending in `holds`.
    ///
    /// A stack service's, and a first-party part's moved in place of one, is named for
    /// the capability it reaches, and one providing nothing has none. A
    /// plugin's is named in a namespace of its own, spelled so no two of its services'
    /// settings meet — and where one would still land on a setting this build names, or
    /// on one any other service here takes for any credential, the answer is nothing, so
    /// the setting is neither read for the plugin nor written for it. So is one ending in
    /// anything but a credential's ending, which is what the spelling's guarantee is made
    /// of.
    #[must_use]
    pub fn setting(&self, filler: &Filler, holds: &str) -> Option<String> {
        if keeps_the_stacks_names(filler) {
            return self.spelled(filler, holds);
        }
        let setting = self.spelled(filler, holds)?;
        let credential = crate::config::CREDENTIAL_SUFFIXES.contains(&holds);
        let taken = self
            .services
            .iter()
            .filter(|one| !(one.id == filler.id && one.origin == filler.origin))
            .flat_map(|one| {
                crate::config::CREDENTIAL_SUFFIXES
                    .iter()
                    .filter_map(|suffix| self.spelled(one, suffix))
            })
            .any(|other| other == setting);
        (credential && !taken && !crate::config::SETTINGS.contains(&setting.as_str()))
            .then_some(setting)
    }
}

impl Fillers {
    /// Every setting a credential of one installed plugin's services is kept under.
    ///
    /// The ones [`Self::setting`] answers for and nothing else, so a name another service
    /// here takes is never among them: what is taken away with a plugin is what was kept
    /// for it.
    #[must_use]
    pub fn kept_for(&self, plugin: &str) -> Vec<String> {
        self.services
            .iter()
            .filter(|one| matches!(&one.origin, Origin::Plugin { named } if named == plugin))
            .flat_map(|one| {
                crate::config::CREDENTIAL_SUFFIXES
                    .iter()
                    .filter_map(move |suffix| self.setting(one, suffix))
            })
            .collect()
    }
}

mod made;
mod naming;

#[cfg(test)]
mod tests;
