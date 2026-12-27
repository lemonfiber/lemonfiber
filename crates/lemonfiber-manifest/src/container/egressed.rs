//! The hosts outside the machine a service reaches through the egress lemonfiber writes
//! beside it, and what each declaration of them is held to.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{Container, NAMESPACED};

/// The field a service declares its egress under.
pub const FIELD: &str = "egress";

/// The Plex link modes an `opens` may be open in.
pub const PLEX_LINK_MODES: [&str; 3] = ["managed", "owner", "fronted"];

/// The hosts outside the machine a service reaches, and the only ones.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceEgress")]
pub struct Egress {
    /// The hosts it reaches whenever it runs.
    pub hosts: Vec<Host>,
    /// Each set of hosts it reaches only while one setting or the Plex link's mode opens it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<Opens>,
    /// The version of the service whose source the hosts were read from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<String>,
}

/// One host outside the machine, and where in the service's source it is reached.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceEgressHost")]
pub struct Host {
    /// The host, a lowercase DNS name of at least two labels.
    pub host: String,
    /// Each `path:line` in the service's source where it is reached.
    pub read_from: Vec<String>,
}

/// Hosts reached only while one condition holds.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceEgressOpens")]
pub struct Opens {
    /// The feature, in the terms the operator reads.
    pub name: String,
    /// The hosts it opens.
    pub hosts: Vec<Host>,
    /// The settings of the plugin's own, open where every one is `on`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<String>,
    /// The Plex link mode it is open in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plex_link: Option<String>,
}

impl Egress {
    /// Every host it may ever be handed, each once, in order.
    #[must_use]
    pub fn every_host(&self) -> BTreeSet<&str> {
        self.hosts
            .iter()
            .chain(self.opens.iter().flat_map(|opens| &opens.hosts))
            .map(|host| host.host.as_str())
            .collect()
    }

    /// The hosts of `hosts` and of each `opens` that `open` answers is open, each once, in
    /// order.
    #[must_use]
    pub fn handed(&self, open: impl Fn(&Opens) -> bool) -> BTreeSet<&str> {
        self.hosts
            .iter()
            .chain(
                self.opens
                    .iter()
                    .filter(|opens| open(opens))
                    .flat_map(|opens| &opens.hosts),
            )
            .map(|host| host.host.as_str())
            .collect()
    }
}

/// What a host standing for every name one label beneath a suffix begins with.
pub const WILDCARD: &str = "*.";

/// The suffix `host` stands for every name one label beneath, where it is written
/// `*.<suffix>`.
#[must_use]
pub fn wildcard_suffix(host: &str) -> Option<&str> {
    host.strip_prefix(WILDCARD)
}

/// Whether a question for `name` is one for `host`, without regard to case: the same name,
/// or, where `host` is written `*.<suffix>`, a name one label beneath that suffix.
#[must_use]
pub fn stands_for(host: &str, name: &str) -> bool {
    match wildcard_suffix(host) {
        Some(suffix) => name
            .split_once('.')
            .is_some_and(|(label, rest)| !label.is_empty() && rest.eq_ignore_ascii_case(suffix)),
        None => name.eq_ignore_ascii_case(host),
    }
}

/// Whether `host` is a lowercase DNS name of at least two labels, none empty, longer
/// than 63 or starting or ending with a hyphen, the last not all digits, and 253 long at
/// most.
#[must_use]
pub fn is_host(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    host.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
        && labels
            .last()
            .is_some_and(|last| !last.chars().all(|c| c.is_ascii_digit()))
}

/// The special-use names that are no name outside the machine, and nor is any name under
/// one, the more specific before the name it is under.
const SPECIAL_USE: [&str; 11] = [
    "localhost",
    "local",
    "internal",
    "lan",
    "localdomain",
    "home.arpa",
    "test",
    "invalid",
    "example",
    "onion",
    "arpa",
];

/// The special-use name `host` is or is under, where it is either.
#[must_use]
pub fn special_use(host: &str) -> Option<&'static str> {
    SPECIAL_USE.into_iter().find(|name| {
        host.strip_suffix(name)
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    })
}

/// Whether `place` is a `path:line` in a source tree: a relative path and a line from 1.
fn is_place(place: &str) -> bool {
    place.rsplit_once(':').is_some_and(|(path, line)| {
        !path.is_empty()
            && !path.starts_with('/')
            && !path.split('/').any(|part| part.is_empty() || part == "..")
            && line.parse::<u32>().is_ok_and(|line| line > 0)
            && !line.starts_with('0')
    })
}

impl Container<'_> {
    pub(super) fn egressed(&self, found: &mut Vec<(String, String)>) {
        let Some(egress) = self.egress else {
            return;
        };
        let at = self.at(FIELD);
        if let Some(network) = self.network {
            let beside = [
                (network.via().is_some(), "network.via"),
                (network.fenced, "network.fenced"),
                (!network.internal.never(), "network.internal"),
                (network.egress_for().is_some(), "network.egress_for"),
            ];
            found.extend(
                beside
                    .into_iter()
                    .filter(|(taken, _)| *taken)
                    .map(|(_, what)| {
                        (
                            at.clone(),
                            format!(
                                "is declared beside {what}, and its egress is its only way out"
                            ),
                        )
                    }),
            );
        }
        let published = [
            (
                self.reached.speaks,
                "speaks, whose contract port is published on the host",
            ),
            (
                self.reached.loopback,
                "a port bound to loopback, which only this machine reaches",
            ),
        ];
        found.extend(
            published
                .into_iter()
                .filter(|(taken, _)| *taken)
                .map(|(_, what)| {
                    (
                        at.clone(),
                        format!(
                            "is declared beside {what}, and nothing of a service declaring egress is published on the host"
                        ),
                    )
                }),
        );
        hosted(&at, "hosts", &egress.hosts, found);
        for (index, opens) in egress.opens.iter().enumerate() {
            let here = format!("{at}.opens[{index}]");
            if opens.name.trim().is_empty() {
                found.push((here.clone(), "names no feature".to_owned()));
            }
            hosted(&here, "hosts", &opens.hosts, found);
            if opens.hosts.is_empty() {
                found.push((here.clone(), "opens no host".to_owned()));
            }
            self.opened(&here, opens, found);
        }
    }

    /// What one `opens`'s condition breaks: not exactly one of `settings` and `plex_link`,
    /// a setting of another namespace or named twice, or a mode that is none.
    fn opened(&self, here: &str, opens: &Opens, found: &mut Vec<(String, String)>) {
        match (opens.settings.is_empty(), &opens.plex_link) {
            (true, None) => found.push((
                here.to_owned(),
                "names neither settings nor plex_link, and is opened by exactly one".to_owned(),
            )),
            (false, Some(_)) => found.push((
                here.to_owned(),
                "names both settings and plex_link, and is opened by exactly one".to_owned(),
            )),
            _ => {}
        }
        if let Some(mode) = &opens.plex_link {
            if !PLEX_LINK_MODES.contains(&mode.as_str()) {
                found.push((
                    format!("{here}.plex_link"),
                    format!("is {mode}, and a Plex link mode is one of {PLEX_LINK_MODES:?}"),
                ));
            }
        }
        let mut seen = BTreeSet::new();
        for setting in &opens.settings {
            if !self.namespaced(setting) {
                found.push((
                    format!("{here}.settings"),
                    format!(
                        "names {setting}, which is not written {}{NAMESPACED}<name> in its own namespace",
                        self.namespace
                    ),
                ));
            }
            if !seen.insert(setting) {
                found.push((format!("{here}.settings"), format!("names {setting} twice")));
            }
        }
    }
}

/// What a list of hosts at `at.field` breaks: a host that is no lowercase DNS name of two
/// labels, one named twice, or one with no place it is read from or a place that is none.
fn hosted(at: &str, field: &str, hosts: &[Host], found: &mut Vec<(String, String)>) {
    let mut seen = BTreeSet::new();
    for host in hosts {
        let here = format!("{at}.{field}");
        if !is_host(&host.host) {
            found.push((
                here.clone(),
                format!(
                    "names {}, which is not a lowercase DNS name of at least two labels",
                    host.host
                ),
            ));
        } else if let Some(name) = special_use(&host.host) {
            found.push((
                here.clone(),
                format!(
                    "names {}, under the special-use name {name}, which names nothing outside the machine",
                    host.host
                ),
            ));
        }
        if !seen.insert(host.host.as_str()) {
            found.push((here.clone(), format!("names {} twice", host.host)));
        }
        if host.read_from.is_empty() {
            found.push((
                here.clone(),
                format!("names {} with no place it is read from", host.host),
            ));
        }
        for place in host.read_from.iter().filter(|place| !is_place(place)) {
            found.push((
                here.clone(),
                format!(
                    "reads {} from {place}, which is not a path:line in the service's source",
                    host.host
                ),
            ));
        }
    }
}

#[cfg(test)]
mod tests;
