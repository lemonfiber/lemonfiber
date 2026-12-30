//! The last rules a VPN guard is handed in a file its image runs after its own: the ones that
//! open a network that was closed from its first moment, and the one refusing the engine's own
//! resolver, which asks from the machine itself.
//!
//! Such a network is closed by what the kernel does with a packet that may not live beyond
//! this machine: each is given one hop, so none leaves, and only the guard's last rules give
//! it more. Each family is closed only where the engine was shown to take both halves.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The file beneath the project directory holding what the engine was last shown to take for
/// each guard's image.
pub const LIFTS_HELD: &str = "fence.lifts";

/// The directory beneath the project directory holding each set of last rules, by its digest.
pub const DIRECTORY: &str = "last-rules";

/// Where the engine passes a name it does not hold itself on to, for a guard handed last rules:
/// to a resolver inside the guard's own network, where none answers before the guard runs one.
/// Left to itself, the engine asks from the machine, past every rule of that network.
pub const RESOLVING: &str = "127.0.0.1";

/// The rule refusing the engine's own resolver, which is always the last.
const REFUSING: [&str; 7] = ["-I", "OUTPUT", "1", "-d", "127.0.0.11", "-j", "DROP"];

/// The rule a tool that keeps rules at all is told apart by.
const KEEPING: [&str; 6] = ["-A", "OUTPUT", "-o", "lo", "-j", "ACCEPT"];

/// The hops a packet is given back, as many as a kernel gives one unasked.
const HOPS: &str = "64";

/// How many characters of the digest of a set of last rules name its file.
const TOLD_APART: usize = 12;

/// A family of addresses a network is closed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// IPv4.
    Four,
    /// IPv6.
    Six,
}

impl Family {
    /// The two.
    pub const ALL: [Self; 2] = [Self::Four, Self::Six];

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Four => "IPv4",
            Self::Six => "IPv6",
        }
    }

    /// The kernel settings of a network closed over it: one hop for every packet.
    #[must_use]
    pub const fn closing(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Four => &[("net.ipv4.ip_default_ttl", "1")],
            Self::Six => &[
                ("net.ipv6.conf.all.hop_limit", "1"),
                ("net.ipv6.conf.default.hop_limit", "1"),
            ],
        }
    }

    /// The program that keeps its rules.
    const fn tool(self) -> &'static str {
        match self {
            Self::Four => "iptables",
            Self::Six => "ip6tables",
        }
    }

    /// The rule giving every packet its hops back.
    fn opening(self) -> String {
        let (target, setting) = match self {
            Self::Four => ("TTL", "--ttl-set"),
            Self::Six => ("HL", "--hl-set"),
        };
        [
            "-t",
            "mangle",
            "-A",
            "POSTROUTING",
            "-j",
            target,
            setting,
            HOPS,
        ]
        .join(" ")
    }

    /// The file its first setting is read back from.
    const fn read_back(self) -> &'static str {
        match self {
            Self::Four => "/proc/sys/net/ipv4/ip_default_ttl",
            Self::Six => "/proc/sys/net/ipv6/conf/all/hop_limit",
        }
    }

    /// The script that says [`super::HOLDS`] where the container it runs in is closed over it
    /// and takes the rule that opens it: with the first of the guard's tools that keeps a
    /// rule at all, as the guards pick theirs.
    #[must_use]
    pub fn trying(self) -> String {
        let (tool, opening, read_back) = (self.tool(), self.opening(), self.read_back());
        format!(
            "[ \"$(cat {read_back})\" = 1 ] || exit 1\n\
             for tool in {tool} {tool}-nft {tool}-legacy; do\n\
             if \"$tool\" {}; then\n\
             \"$tool\" {opening} && echo {}\nexit\nfi\ndone\nexit 1\n",
            KEEPING.join(" "),
            super::HOLDS
        )
    }
}

/// Which families a guard's network is closed over from its first moment, and opened again by
/// the guard's last rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lifts {
    /// IPv4.
    pub four: bool,
    /// IPv6.
    pub six: bool,
}

impl Lifts {
    /// Whether the network is closed over `family` from its first moment.
    #[must_use]
    pub const fn over(self, family: Family) -> bool {
        match family {
            Family::Four => self.four,
            Family::Six => self.six,
        }
    }

    /// Each family it is closed over.
    fn families(self) -> impl Iterator<Item = Family> {
        Family::ALL
            .into_iter()
            .filter(move |family| self.over(*family))
    }

    /// The guard's last rules, one to a line.
    #[must_use]
    pub fn rules(self) -> String {
        self.families()
            .map(|family| format!("{} {}\n", family.tool(), family.opening()))
            .chain(std::iter::once(format!(
                "{} {}\n",
                Family::Four.tool(),
                REFUSING.join(" ")
            )))
            .collect()
    }

    /// The kernel settings the guard's network starts with.
    #[must_use]
    pub fn sysctls(self) -> BTreeMap<&'static str, &'static str> {
        self.families()
            .flat_map(|family| family.closing().iter().copied())
            .collect()
    }

    /// The name of the file holding these rules, which is another where they are.
    #[must_use]
    pub fn file(self) -> String {
        crate::ports::digest::sha256(&self.rules())
            .chars()
            .take(TOLD_APART)
            .collect()
    }

    /// Every set of last rules there is.
    #[must_use]
    pub fn every() -> [Self; 4] {
        [(false, false), (false, true), (true, false), (true, true)]
            .map(|(four, six)| Self { four, six })
    }
}

/// Where the project mounts the file named `file` from.
#[must_use]
pub fn source(file: &str) -> String {
    format!("./{DIRECTORY}/{file}")
}

#[cfg(test)]
mod tests;
