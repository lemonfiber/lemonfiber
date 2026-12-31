//! What a plugin's services get at beyond a place of their own in the stack, and what an
//! update adds to that or takes from it.

use lemonfiber_manifest::container::{Fields, Network, Posture, UserMode};
use serde::Serialize;

use super::container::{published, reaches_host, user_of};
use super::installed::{Installed, Placed, Reached};
use crate::fence::Rules;
use crate::project::entry::Tier;

/// The kinds of access, each with the name the contract gives it.
macro_rules! kinds {
    ($($(#[$doc:meta])+ $kind:ident = $name:literal,)+) => {
        /// A kind of access this build knows.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Kind {
            $($(#[$doc])+ $kind,)+
        }

        impl Kind {
            /// The name of every kind this build knows.
            pub const KNOWN: &'static [&'static str] = &[$($name,)+];

            /// The name the contract gives it.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$kind => $name,)+
                }
            }
        }
    };
}

kinds! {
    /// Reading the library.
    LibraryRead = "library-read",
    /// Changing files in the library.
    LibraryChange = "library-change",
    /// Writing the files of another service.
    ServiceFiles = "service-files",
    /// A port open on this machine alone.
    MachinePort = "machine-port",
    /// A port open to the household's network.
    HouseholdPort = "household-port",
    /// A name the household reaches it by through the stack's proxy.
    HouseholdName = "household-name",
    /// Reaching the internet, where the plugin says in words what it reaches there.
    Internet = "internet",
    /// Reaching one declared host on the internet.
    InternetHost = "internet-host",
    /// Reaching the other devices on the household's network.
    HouseholdDevices = "household-devices",
    /// Running inside the network of the service it names.
    ServiceNetwork = "service-network",
    /// Running inside the network of whatever fills the capability it names.
    CapabilityNetwork = "capability-network",
    /// Reaching this machine by name.
    Machine = "machine",
    /// A kernel capability a privileged shape gives.
    KernelCapability = "kernel-capability",
    /// A device of this machine a privileged shape gives.
    Device = "device",
    /// The group owning the devices a privileged shape gives.
    DeviceGroup = "device-group",
    /// The rights a service has that is not held as tightly as one can be.
    Rights = "rights",
    /// Running as a user the image chooses.
    ImageUser = "image-user",
}

/// One thing a plugin's service gets at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginAccess")]
pub struct Access {
    /// The service.
    pub service: String,
    /// What kind of access it is: one of the schema's `examples`, which are every kind this
    /// version knows, or one a later version adds. A reader that does not know a kind shows
    /// `said`.
    #[schemars(extend("examples" = Kind::KNOWN))]
    pub kind: String,
    /// Which one of that kind: the service, port, name, host, device or capability, or what
    /// the plugin says it reaches; absent where the kind says it all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The feature of the plugin that has to be on for it, in the plugin's words; absent
    /// where it is there whenever the service runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub while_on: Option<String>,
    /// What the service can do with it, in words that follow `can`, `would` or `no longer`.
    pub said: String,
    /// What the version it replaces said it reaches there, where that said something else: a
    /// new destination and the same one worded anew read alike.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}

/// One thing nearly every service gets at, said once for the plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginCommonAccess")]
pub struct Common {
    /// What kind of access it is, named as an access's `kind` is and as open.
    #[schemars(extend("examples" = COMMON.map(Kind::name)))]
    pub kind: String,
    /// Every service of the plugin that gets at it and was not there before, at least one.
    pub services: Vec<String>,
    /// What they can do with it, in words that follow their names.
    pub said: String,
}

/// The kinds said once for the plugin where its services are new.
const COMMON: [Kind; 2] = [Kind::HouseholdDevices, Kind::ImageUser];

/// One access, and whether a service has it unless its manifest gives it up.
struct Held {
    access: Access,
    ordinary: bool,
}

/// What the services of `would` get at that they did not in `was`: everything beyond the
/// ordinary where the service is new, and whatever is new where it is not.
#[must_use]
pub fn gets(was: Option<&Installed>, would: &Installed) -> Vec<Access> {
    let earlier = was.map(held).unwrap_or_default();
    beyond(would, was)
        .into_iter()
        .map(|new| {
            let before = internet_of(&earlier, &new)
                .and_then(|said| said.to.clone())
                .filter(|_| new.kind == Kind::Internet.name());
            Access { before, ..new }
        })
        .collect()
}

/// What the services of `would` that were not in `was` get at as nearly every service does,
/// each said once with the services it is true of; nothing of one true of none.
#[must_use]
pub fn common(was: Option<&Installed>, would: &Installed) -> Vec<Common> {
    let found = held(would);
    COMMON
        .into_iter()
        .filter_map(|kind| {
            let mut of = found
                .iter()
                .filter(|held| held.ordinary && held.access.kind == kind.name())
                .map(|held| &held.access)
                .filter(|access| !was.is_some_and(|was| brings(was, &access.service)))
                .peekable();
            let said = format!("can {}", of.peek()?.said);
            Some(Common {
                kind: kind.name().to_owned(),
                services: of.map(|access| access.service.clone()).collect(),
                said,
            })
        })
        .collect()
}

/// Whether `installed` has the service `id`.
fn brings(installed: &Installed, id: &str) -> bool {
    installed.services.iter().any(|placed| placed.service == id)
}

/// What the services of `was` got at that they no longer do in `would`. What a service says
/// it reaches on the internet is lost only where it reaches nothing there any more.
#[must_use]
pub fn loses(was: &Installed, would: &Installed) -> Vec<Access> {
    let after = held(would);
    beyond(was, Some(would))
        .into_iter()
        .filter(|lost| lost.kind != Kind::Internet.name() || internet_of(&after, lost).is_none())
        .collect()
}

/// What the service of `one` reaches on the internet in `held`, where it says so in words or
/// does not say.
fn internet_of<'a>(held: &'a [Held], one: &Access) -> Option<&'a Access> {
    held.iter()
        .map(|held| &held.access)
        .find(|access| access.service == one.service && access.kind == Kind::Internet.name())
}

/// What `one` gets at and `other` does not, the ordinary only for a service both have.
fn beyond(one: &Installed, other: Option<&Installed>) -> Vec<Access> {
    let others = other.map(held).unwrap_or_default();
    let both = |service: &str| other.is_some_and(|other| brings(other, service));
    held(one)
        .into_iter()
        .filter(|held| !others.iter().any(|other| other.access == held.access))
        .filter(|held| !held.ordinary || both(&held.access.service))
        .map(|held| held.access)
        .collect()
}

/// Everything the services of `installed` get at, in the order the record keeps them.
fn held(installed: &Installed) -> Vec<Held> {
    installed
        .services
        .iter()
        .flat_map(|placed| {
            let mut found = Found::of(placed);
            found.judged(placed);
            found.files(installed, placed);
            found.ports(placed);
            found.network(placed);
            found.outside(placed);
            found.rights(placed);
            if reaches_host(installed, placed) {
                found.adds(Kind::Machine, None, "reach this machine by name".to_owned());
            }
            found.held
        })
        .collect()
}

/// What one service was found to get at.
struct Found<'a> {
    service: &'a str,
    held: Vec<Held>,
}

impl<'a> Found<'a> {
    fn of(placed: &'a Placed) -> Self {
        Self {
            service: &placed.service,
            held: Vec::new(),
        }
    }

    /// Add an access beyond the ordinary.
    fn adds(&mut self, kind: Kind, to: Option<String>, said: String) {
        self.held.push(self.access(kind, to, said, false));
    }

    /// Add an access a service has unless its manifest gives it up.
    fn ordinarily(&mut self, kind: Kind, said: &str) {
        self.held
            .push(self.access(kind, None, said.to_owned(), true));
    }

    fn access(&self, kind: Kind, to: Option<String>, said: String, ordinary: bool) -> Held {
        Held {
            access: Access {
                service: self.service.to_owned(),
                kind: kind.name().to_owned(),
                to,
                while_on: None,
                said,
                before: None,
            },
            ordinary,
        }
    }

    /// The library, with every field of the record judged: read here or by one of the
    /// readings beside this one, or no access.
    ///
    /// No access: what its image is, its name and entry on the dashboard, its health, what it
    /// provides, speaks and offers, its memory and its schedule; its own configuration
    /// directory, mount tree, scratch paths, arguments and certificate; the pictures it is
    /// given; its siblings; and where it says its accounts are. What it asks of the stack
    /// and each credential it is granted are stated apart.
    fn judged(&mut self, placed: &Placed) {
        let Placed {
            service: _,
            image: _,
            digest: _,
            tag: _,
            built_on: _,
            config_path: _,
            takes_data,
            reached: _,
            provides: _,
            name: _,
            description: _,
            icon: _,
            health: _,
            hidden: _,
            listens: _,
            contract: _,
            media_types: _,
            networks: _,
            speaks: _,
            offers: _,
            fronts: _,
            upstream: _,
            native: _,
            replaces: _,
            shape: _,
            asks: _,
            fields,
            reaches: _,
            asks_for: _,
            memory_mib: _,
            starting: _,
        } = placed;
        let Fields {
            publish: _,
            data_ro,
            config_ro: _,
            mount: _,
            shares_config: _,
            rehearsal: _,
            joins: _,
            with: _,
            accounts_in: _,
            accounts_at: _,
            pictures: _,
            rebuilt: _,
            tmpfs: _,
            env: _,
            user_mode: _,
            posture: _,
            mem_limit_mib: _,
            network: _,
            egress: _,
            certificate: _,
            container_hostname: _,
            args: _,
            checked: _,
            schedule: _,
            metrics: _,
        } = fields;
        if *takes_data {
            self.adds(Kind::LibraryRead, None, "read your library".to_owned());
            if !data_ro {
                self.adds(
                    Kind::LibraryChange,
                    None,
                    "change and delete files in your library".to_owned(),
                );
            }
        }
    }

    /// The files of the other services of its plugin it writes.
    fn files(&mut self, installed: &Installed, placed: &Placed) {
        for shared in super::sharing(installed) {
            if shared.adapter == placed.service {
                let said = format!("read and change all files of {}", shared.upstream);
                self.adds(Kind::ServiceFiles, Some(shared.upstream), said);
            }
        }
    }

    /// Each port it is reached on, and the name the household reaches it by.
    fn ports(&mut self, placed: &Placed) {
        for (tier, port, _) in published(placed) {
            self.adds(
                Kind::MachinePort,
                Some(port.to_string()),
                format!("be reached from this machine on port {port}"),
            );
            if tier == Tier::Household {
                self.household(port);
            }
        }
        if let Some(port) = placed.lan() {
            self.household(port);
        }
        if let Some(name) = placed.reached.as_ref().and_then(Reached::hostname) {
            self.adds(
                Kind::HouseholdName,
                Some(name.to_owned()),
                format!(
                    "be reached from your home network as {name}, where the stack runs a proxy"
                ),
            );
        }
    }

    fn household(&mut self, port: u16) {
        self.adds(
            Kind::HouseholdPort,
            Some(port.to_string()),
            format!("be reached from your home network on port {port}"),
        );
    }

    /// The network of another service it runs inside, or the household's devices where
    /// nothing keeps it from them.
    fn network(&mut self, placed: &Placed) {
        let Network {
            via,
            fenced: _,
            internal: _,
            egress_for: _,
            fronted: _,
        } = placed.fields.network.clone().unwrap_or_default();
        if let Some(capability) = via {
            let said = format!("use the network of the service that fills {capability} as its own");
            self.adds(Kind::CapabilityNetwork, Some(capability), said);
        } else if let Some(guard) = placed.inside() {
            self.adds(
                Kind::ServiceNetwork,
                Some(guard.to_owned()),
                format!("use the network of {guard} as its own"),
            );
        } else if placed.rules().is_none() && !placed.egressed() {
            self.ordinarily(
                Kind::HouseholdDevices,
                "reach the other devices in your home",
            );
        }
    }

    /// What it reaches on the internet: each host it declares, or what it says in words, or
    /// that it does not say. Nothing where it is held inside the stack.
    fn outside(&mut self, placed: &Placed) {
        if placed.rules() == Some(Rules::Inward) {
            return;
        }
        if let Some(egress) = &placed.fields.egress {
            for host in &egress.hosts {
                self.adds(
                    Kind::InternetHost,
                    Some(host.host.clone()),
                    format!("reach {} on the internet", host.host),
                );
            }
            for opens in &egress.opens {
                for host in &opens.hosts {
                    let mut opened = self.access(
                        Kind::InternetHost,
                        Some(host.host.clone()),
                        format!(
                            "reach {} on the internet while {} is on",
                            host.host, opens.name
                        ),
                        false,
                    );
                    opened.access.while_on = Some(opens.name.clone());
                    self.held.push(opened);
                }
            }
            return;
        }
        match placed.reaches.as_deref() {
            Some("") => {}
            Some(reaches) => self.adds(
                Kind::Internet,
                Some(reaches.to_owned()),
                format!("reach the internet: {reaches}"),
            ),
            None => self.adds(
                Kind::Internet,
                None,
                "reach the internet, and its plugin does not say where".to_owned(),
            ),
        }
    }

    /// What its privileged shape gives it, how tightly it is held and who it runs as.
    fn rights(&mut self, placed: &Placed) {
        if let Some(shape) = placed.shape {
            for grant in shape.grants() {
                self.adds(
                    Kind::KernelCapability,
                    Some((*grant).to_owned()),
                    format!("use the {grant} kernel capability"),
                );
            }
            for device in shape.devices() {
                self.adds(
                    Kind::Device,
                    Some((*device).to_owned()),
                    format!("use the {device} device of this machine"),
                );
            }
            if shape.grouped() {
                self.adds(
                    Kind::DeviceGroup,
                    None,
                    "act as the group that owns that device on this machine".to_owned(),
                );
            }
        }
        match placed.fields.posture {
            Posture::Confined => {}
            Posture::Standard => self.ordinarily(
                Kind::Rights,
                "hold the usual kernel capabilities and write in its own container",
            ),
        }
        match user_of(placed) {
            UserMode::Uid => {}
            UserMode::IdsIn(_) | UserMode::Image => self.ordinarily(
                Kind::ImageUser,
                "start as a user the image chooses, which can be root",
            ),
        }
    }
}

#[cfg(test)]
mod tests;
