//! The container fields a service declares, one closed and typed set for a stack's
//! service and a plugin's alike, and the rules every one of them is held to.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub mod answering;
mod apis;
mod certified;
mod checked;
pub mod choices;
mod described;
pub mod earlier;
pub mod egressed;
mod lasting;
mod metered;
mod mounted;
mod named;
mod paths;
mod ports;
mod record;
mod routed;
mod shape;
mod started;
mod timed;
pub mod trying;
mod user;
mod values;
pub mod within;
mod words;

pub use apis::Apis;
pub use certified::{Certificate, MOST_NAMES};
pub use checked::{Checked, Checking, INTERVAL_S, RETRIES, RUN_S, START_S};
pub use described::{draws_nothing, undescribed, LONGEST_DESCRIPTION};
pub use metered::{is_series_name, Metrics};
pub use named::{is_icon, is_label, is_picture, no_picture};
use paths::target;
pub use paths::{holds_pictures, is_plain, is_source, is_target, lies_inside, shares_a_source};
pub use paths::{PICTURES, PICTURES_OWED};
pub use ports::{doubled, exposed, exposes, inside, published, reached, Reach};
pub use record::Fields;
pub use shape::Shape;
pub use started::{LONGEST_ARG, MOST_ARGS};
pub use user::{IdVariables, UserMode, UserModeName, UserModeWritten};
use values::{narrowed, unshown};
pub use values::{
    CarriedFrom, Constant, Format, Minted, MintedAs, RecordedWith, Secret, SecretOf, Setting,
    UrlOf, Value, MINTED_STAND_IN, RECORDED_MINTED,
};
pub use words::{is_api_name, is_variable, UNVARIABLE};

/// Where a service's configuration directory lands when it names nowhere.
pub const CONFIGURATION: &str = "/config";

/// Where the single data mount lands inside every container that takes data.
pub const DATA: &str = "/data";

/// Where lemonfiber mounts the program a service inside another's network waits behind.
pub const WAITING_IN: &str = "/lemonfiber";

/// The host's render devices, which the `render` shape adds where the host has them.
pub const RENDER_DEVICE: &str = "/dev/dri";

/// The variable lemonfiber writes the operator's time zone into.
pub const ZONE: &str = "TZ";

/// The variable an image following the LinuxServer.io convention reads the operator's uid
/// from.
pub const PUID: &str = "PUID";

/// The variable an image following the LinuxServer.io convention reads the operator's gid
/// from.
pub const PGID: &str = "PGID";

/// The variables lemonfiber writes itself, which no manifest may name.
pub const RESERVED: [&str; 3] = [ZONE, PUID, PGID];

/// The core-published setting holding the operator's domain.
pub const DOMAIN: &str = "domain";

/// The core-published setting holding the address the household reaches this machine at.
pub const LAN_HOST: &str = "lan-host";

/// The core-published setting holding the zone the stack runs in, which it also writes
/// as [`ZONE`].
pub const TIMEZONE: &str = "timezone";

/// The core-published setting holding the house's language and region as a
/// `language-REGION` tag.
pub const LOCALE: &str = "locale";

/// The settings the core publishes to every service.
pub const PUBLISHED: [&str; 4] = [DOMAIN, LAN_HOST, TIMEZONE, LOCALE];

/// The egress guard's capability.
pub const EGRESS_GUARD: &str = "network.egress-guard";

/// The media server's capability.
pub const MEDIA_SERVE: &str = "media.serve";

/// The household proxy's capability.
pub const PROXY_FRONT: &str = "proxy.front";

/// The stream guard's capability, whose filler the core hands a certificate.
pub const STREAM_GUARD: &str = "stream.guard";

/// The id lemonfiber runs its pass service under, which no service of the stack or of a
/// plugin may take.
pub const PASS_SERVICE: &str = "pass";

/// The media a service files, in the stack manifest's vocabulary.
pub const MEDIA: [&str; 7] = [
    "tv",
    "movies",
    "music",
    "books",
    "comics",
    "audiobooks",
    "podcasts",
];

/// The capabilities a service may run inside the network of.
pub const VIA: [&str; 1] = [EGRESS_GUARD];

/// The fields the service model retired, each still read so it is refused naming what
/// replaces it.
pub const RETIRED: [&str; 3] = ["grants", "capabilities", "depends_on"];

/// What separates a setting's or a secret's namespace from its name.
pub const NAMESPACED: char = ':';

/// A further port a service publishes on its tier.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServicePublish")]
pub struct Publish {
    /// Where it is published on the host.
    pub port: u16,
    /// Where it answers inside the container, `port` where absent.
    #[serde(default)]
    pub listens: Option<u16>,
}

/// A further path mounted from the service's own mount tree.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceMount")]
pub struct Mount {
    /// The relative path inside the mount tree.
    pub from: String,
    /// The absolute path inside the container.
    pub to: String,
    /// Whether it is mounted read-only.
    #[serde(default)]
    pub ro: bool,
}

/// A sibling of an adapter's plugin standing in as its upstream's rehearsal instance, and
/// where the adapter finds its whole configuration directory.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceRehearsal")]
pub struct Rehearsal {
    /// The sibling service, by id.
    pub service: String,
    /// The absolute path inside the adapter its configuration directory lands at.
    pub at: String,
}

/// How tightly the container is held.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "ServicePosture")]
pub enum Posture {
    /// Six kernel capabilities, no privilege gained, a bounded process count.
    #[default]
    Standard,
    /// A read-only root and no kernel capability at all, besides.
    Confined,
}

/// The network a service runs inside instead of its own, its filler's, a fence's or the
/// egress guard's it fronts, or the sibling it carries out of the machine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceNetwork")]
pub struct Network {
    /// The capability whose filler's network it runs inside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// Whether it fetches whatever address it is handed, and so runs inside a fence that
    /// refuses every private address.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fenced: bool,
    /// Whether it is held inside the stack, behind a fence passing only what is inside its
    /// own networks.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub internal: bool,
    /// The service of its own plugin it carries out of the machine, holding nothing, where
    /// it is that service's egress.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub egress_for: Option<String>,
    /// Whether it runs inside the network of the egress guard it fronts, with none of its
    /// own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fronted: bool,
}

impl Network {
    /// The capability whose filler's network it runs inside, where it takes one.
    #[must_use]
    pub fn via(&self) -> Option<&str> {
        self.via.as_deref()
    }

    /// The service of its own plugin it carries out of the machine, where it is one's egress.
    #[must_use]
    pub fn egress_for(&self) -> Option<&str> {
        self.egress_for.as_deref()
    }
}

impl Posture {
    /// Whether it is the standard posture.
    #[must_use]
    pub const fn is_standard(&self) -> bool {
        matches!(self, Self::Standard)
    }
}

/// What reaches a service beside the ports it publishes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reached {
    /// Whether it speaks a capability contract.
    pub speaks: bool,
    /// Whether it declares the tier it binds to.
    pub binds: bool,
    /// Whether the port it publishes is reached from this machine alone.
    pub loopback: bool,
}

/// One service's container fields, borrowed from whichever manifest declares them.
#[derive(Debug, Clone, Copy)]
pub struct Container<'a> {
    /// The service's id.
    pub id: &'a str,
    /// The namespace its own settings are written in.
    pub namespace: &'a str,
    /// Where it is published on the host.
    pub port: Option<u16>,
    /// Where it answers inside the container.
    pub listens: Option<u16>,
    /// Its further published ports.
    pub publish: &'a [Publish],
    /// Whether it takes the data mount.
    pub takes_data: bool,
    /// Whether it takes the data mount read-only.
    pub data_ro: bool,
    /// Where its configuration directory lands.
    pub config_path: Option<&'a str>,
    /// Whether its configuration directory is read-only.
    pub config_ro: bool,
    /// Its further mounts.
    pub mounts: &'a [Mount],
    /// Where the pictures its page shows are mounted.
    pub pictures: Option<&'a str>,
    /// Where the configuration directory of the service it fronts is mounted.
    pub shares_config: Option<&'a str>,
    /// The sibling it configures as its upstream's rehearsal instance, where it names one.
    pub rehearsal: Option<&'a Rehearsal>,
    /// The paths beneath its configuration directory it rebuilds.
    pub rebuilt: &'a [String],
    /// The service of its own plugin it stands in front of.
    pub fronts: Option<&'a str>,
    /// Its scratch paths in memory.
    pub tmpfs: &'a [String],
    /// Its environment.
    pub env: &'a BTreeMap<String, Value>,
    /// The secrets its manifest declares.
    pub secrets: &'a [Secret],
    /// Who it runs as, where declared.
    pub user_mode: Option<&'a UserMode>,
    /// How tightly it is held.
    pub posture: Posture,
    /// Its memory ceiling.
    pub mem_limit_mib: Option<u32>,
    /// The network it runs inside.
    pub network: Option<&'a Network>,
    /// The hosts outside the machine it reaches through an egress, where it declares them.
    pub egress: Option<&'a egressed::Egress>,
    /// Its privileged shape.
    pub shape: Option<Shape>,
    /// Where its image reads its last firewall commands, where it declares it.
    pub last_rules: Option<&'a str>,
    /// The certificate lemonfiber makes for it, where it declares one.
    pub certificate: Option<&'a Certificate>,
    /// The name its container knows itself by, where it declares one.
    pub hostname: Option<&'a str>,
    /// The capabilities it provides.
    pub provides: &'a [String],
    /// What reaches it beside the ports it publishes.
    pub reached: Reached,
    /// The arguments handed to its image's own entrypoint, where it declares them.
    pub args: Option<&'a [String]>,
    /// How it is told up, where it declares it.
    pub health: Option<Checking<'a>>,
    /// When it runs, where it is a run-and-exit service.
    pub schedule: Option<&'a crate::schedule::Schedule>,
    /// The exporter it is scraped through, where it declares one.
    pub metrics: Option<&'a Metrics>,
    /// Each kernel capability an earlier format granted it.
    pub grants: &'a [String],
    /// Each service an earlier format started before it.
    pub depends_on: &'a [String],
}

impl Container<'_> {
    /// Where its configuration directory lands inside the container.
    #[must_use]
    pub fn configuration(&self) -> &str {
        self.config_path.unwrap_or(CONFIGURATION)
    }

    /// Who it runs as, the declared mode or the one its kind requires.
    #[must_use]
    pub fn user(&self) -> UserMode {
        UserMode::of(self.user_mode, self.reached.speaks, self.posture)
    }

    /// Every rule its fields break, each as where and what.
    #[must_use]
    pub fn broken(&self) -> Vec<(String, String)> {
        let mut found = Vec::new();
        self.published(&mut found);
        self.placed(&mut found);
        self.mounted(&mut found);
        self.lasting(&mut found);
        self.environed(&mut found);
        self.held(&mut found);
        self.routed(&mut found);
        self.egressed(&mut found);
        self.retired(&mut found);
        self.started(&mut found);
        self.checked(&mut found);
        self.timed(&mut found);
        self.metered(&mut found);
        if let Some(wrong) = self.hostname.and_then(named::wrong) {
            found.push((self.at(named::FIELD), wrong));
        }
        found
    }

    /// Each field the service model retired, refused naming what replaces it.
    fn retired(&self, found: &mut Vec<(String, String)>) {
        for granted in self.grants {
            let refusal = match Shape::ALL
                .into_iter()
                .find(|shape| shape.grants().contains(&granted.as_str()))
            {
                Some(shape) => format!(
                    "{granted} is refused; shape = \"{}\" grants it",
                    shape.name()
                ),
                None => format!("{granted} is refused, and no shape grants it"),
            };
            found.push((self.at("grants"), refusal));
        }
        for on in self.depends_on {
            found.push((
                self.at("depends_on"),
                format!("{on} is refused; network = {{ via = \"<capability>\" }} replaces it"),
            ));
        }
    }

    /// Each rule the arguments it is started with break.
    fn started(&self, found: &mut Vec<(String, String)>) {
        let Some(args) = self.args else {
            return;
        };
        for (entry, what) in started::unfit_args(args) {
            let field = entry.map_or_else(
                || started::FIELD.to_owned(),
                |at| format!("{}[{at}]", started::FIELD),
            );
            found.push((self.at(&field), what));
        }
    }

    /// Each rule its health breaks.
    fn checked(&self, found: &mut Vec<(String, String)>) {
        for (field, what) in self.health.iter().flat_map(Checking::unfit) {
            found.push((self.at(&field), what));
        }
    }

    /// Each rule its schedule breaks, where it is a run-and-exit service.
    fn timed(&self, found: &mut Vec<(String, String)>) {
        let Some(schedule) = self.schedule else {
            return;
        };
        for (part, what) in timed::untimed(self, schedule) {
            found.push((self.at(&format!("{}{part}", timed::FIELD)), what));
        }
    }

    /// Each way the exporter it declares names nothing to scrape.
    fn metered(&self, found: &mut Vec<(String, String)>) {
        let Some(metrics) = self.metrics else {
            return;
        };
        for (part, what) in metered::unmetered(metrics) {
            found.push((self.at(&format!("{}{part}", metered::FIELD)), what));
        }
    }

    fn at(&self, field: &str) -> String {
        format!("service {}.{field}", self.id)
    }

    fn published(&self, found: &mut Vec<(String, String)>) {
        if self.port.is_none() && !self.publish.is_empty() {
            found.push((
                self.at("publish"),
                "publishes further ports but declares no port".to_owned(),
            ));
        }
        let mut seen = Vec::new();
        for port in published(self.port, self.publish) {
            if seen.contains(&port) {
                found.push((self.at("publish"), format!("publishes {port} twice")));
            }
            seen.push(port);
        }
    }

    fn environed(&self, found: &mut Vec<(String, String)>) {
        for (name, value) in self.env {
            let at = self.at(&format!("env.{name}"));
            if !is_variable(name) {
                found.push((at.clone(), UNVARIABLE.to_owned()));
            }
            if RESERVED.contains(&name.as_str()) {
                found.push((at.clone(), format!("{name} is lemonfiber's to write")));
            }
            found.extend(self.valued(value).map(|wrong| (at.clone(), wrong)));
        }
        for (name, wrong) in answering::unfit(self) {
            found.push((self.at(&format!("env.{name}")), wrong));
        }
    }

    fn valued(&self, value: &Value) -> impl Iterator<Item = String> {
        let (shown, named) = match value {
            Value::Constant(constant) => (unshown(constant), None),
            Value::Setting(setting) => (
                unshown(&setting.default).or_else(|| {
                    setting
                        .recorded_with
                        .as_ref()
                        .and_then(RecordedWith::unshown)
                }),
                self.settled(&setting.setting),
            ),
            Value::Url(url) => (
                self.provides.contains(&url.url_of).then(|| {
                    format!(
                        "asks for the address of {}, which it provides itself; nothing asks \
                             itself",
                        url.url_of
                    )
                }),
                narrowed(url),
            ),
            Value::Secret(secret) => (
                None,
                (!self.declares(&secret.secret)).then(|| {
                    format!(
                        "names secret {}, which the manifest does not declare",
                        secret.secret
                    )
                }),
            ),
        };
        shown.into_iter().chain(named)
    }

    fn settled(&self, setting: &str) -> Option<String> {
        if !self.owns(setting) {
            return Some(format!(
                "names setting {setting}, which is neither one the core publishes nor in the {} \
                 namespace",
                self.namespace
            ));
        }
        setting
            .split_once(NAMESPACED)
            .filter(|(_, name)| self.declares(name))
            .map(|_| format!("names setting {setting}, which a secret it declares is also named"))
    }

    fn declares(&self, secret: &str) -> bool {
        self.secrets.iter().any(|declared| declared.id == secret)
    }

    fn owns(&self, setting: &str) -> bool {
        PUBLISHED.contains(&setting) || self.namespaced(setting)
    }

    /// Whether `setting` is written `<namespace>:<name>` in its own namespace, with a name.
    fn namespaced(&self, setting: &str) -> bool {
        setting
            .split_once(NAMESPACED)
            .is_some_and(|(space, name)| space == self.namespace && !name.is_empty())
    }

    fn held(&self, found: &mut Vec<(String, String)>) {
        if let Some(variables) = self.user_mode.and_then(UserMode::ids_in) {
            self.named_ids(variables, found);
        }
        if (self.reached.speaks || self.posture == Posture::Confined)
            && self.user() != UserMode::Uid
        {
            found.push((
                self.at("user_mode"),
                "must be uid for a service that speaks a contract or is confined".to_owned(),
            ));
        }
        if let (Posture::Confined, Some(shape)) = (self.posture, self.shape) {
            found.push((
                self.at("shape"),
                format!(
                    "is confined and takes {}, which a confined service may not",
                    shape.name()
                ),
            ));
        }
        if self.mem_limit_mib == Some(0) {
            found.push((self.at("mem_limit_mib"), "is zero".to_owned()));
        }
    }
}

mod fields;
#[cfg(test)]
mod tests;
