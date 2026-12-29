//! The fence lemonfiber writes beside each service that declares `network.fenced` or
//! `network.internal`, or is confined and publishes a port: a container holding the
//! service's networks and published ports, which alone is given `NET_ADMIN` and installs the
//! rules refusing every private address and the host's own, or, holding a service inside the
//! stack or a confined one publishing a port, every address outside the stack's own
//! networks. The service runs inside its network namespace and starts only once it is
//! healthy.

use std::collections::BTreeMap;
use std::net::IpAddr;

use lemonfiber_manifest::container::Network;

use crate::topology::Topology;

pub(crate) mod asking;
pub mod lasting;

/// Every refusal a start answers with for a fenced service: one it names that no fence can
/// be written for, and any it would install or leave out on an engine not shown to hold a
/// fence's rules.
pub const REFUSALS: [crate::error::Code; 2] = [
    crate::error::codes::stack::SERVICE_UNFENCED,
    crate::error::codes::stack::FENCE_UNHELD,
];

/// What a fence's id is its service's id followed by.
pub const SUFFIX: &str = "-fence";

/// The variable the fence reads the host's own addresses from.
pub const HOST_ADDRESSES: &str = "LEMONFIBER_FENCE_HOST_ADDRESSES";

/// The variable a fence holding its service inside the stack reads its networks from.
pub const NETWORKS: &str = "LEMONFIBER_FENCE_NETWORKS";

/// The variable a fence holding its service inside the stack reads the names of the
/// stack's services a question may ask for from.
pub const NAMES: &str = "LEMONFIBER_FENCE_NAMES";

/// The variable a fence holding its service inside the stack reads each stand-in it lets a
/// new connection through to from.
pub const PASSES: &str = "LEMONFIBER_FENCE_PASSES";

/// The variable a fence reporting its refusals reads the link-local discovery its service
/// sends from, which it drops unreported.
pub const DISCOVERY: &str = "LEMONFIBER_FENCE_DISCOVERY";

/// The variable asking a fence holding its service inside the stack to report each
/// question and connection it refuses.
pub const REPORTED: &str = "LEMONFIBER_FENCE_REPORTED";

/// What [`REPORTED`] holds to have every refusal reported.
pub const EVERY_REFUSAL: &str = "refusals";

/// What a reported refusal of a question opens with, before the name asked for.
const REFUSED_QUESTION: &str = "fence: refused question ";

/// What a reported refusal of a connection opens with, before its address and port.
const REFUSED_CONNECTION: &str = "fence: refused connection ";

/// One host a fence lets a new connection through to, named in its own hosts file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pass {
    /// The name the hosts file gives its address under.
    pub host: String,
    /// The one port a connection to it is let through on.
    pub port: u16,
    /// The port on the same address such a connection is carried to, where it is not
    /// [`Self::port`].
    pub answered: Option<u16>,
}

/// `passes` as the fence reads them from [`PASSES`]: each host, its port and the port it is
/// carried to where there is one, joined by `:`, separated by a comma.
#[must_use]
pub fn passes(passes: &[Pass]) -> String {
    passes
        .iter()
        .map(|pass| match pass.answered {
            Some(answered) => format!("{}:{}:{answered}", pass.host, pass.port),
            None => format!("{}:{}", pass.host, pass.port),
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// What `line`, written by a fence reporting its refusals, says it refused: the name a
/// question asked for, or the address a connection was opened to, written as the fence
/// wrote it; nothing where the line reports no refusal, or a connection to an address
/// reserved for documentation, which reaches nothing anywhere.
#[must_use]
pub fn refused(line: &str) -> Option<&str> {
    let line = line.trim_end();
    if let Some(name) = line.strip_prefix(REFUSED_QUESTION) {
        return Some(name);
    }
    let rest = line.strip_prefix(REFUSED_CONNECTION)?;
    let address = rest.split(' ').next().unwrap_or(rest);
    let documented = address
        .parse::<IpAddr>()
        .is_ok_and(lemonfiber_outward::documentation);
    (!documented).then_some(address)
}

/// What separates a network's subnet from its gateway in [`NETWORKS`].
const GATEWAY_AFTER: char = '=';

/// The arguments a fence holding its service inside the stack runs with.
pub const STACK: [&str; 1] = ["stack"];

/// The one DNS search domain a fence holding its service inside the stack is written with,
/// so a name is resolved as written.
pub const SEARCHED: [&str; 1] = ["."];

/// The one capability a fence is given back.
pub const GRANTED: [&str; 1] = ["NET_ADMIN"];

/// The file beneath the project directory holding the addresses of the engine's host,
/// one to a line, as the engine last answered them.
pub const HELD: &str = "fence.addresses";

/// The file beneath the project directory holding [`HOLDS`] where the engine's containers
/// last held the rules a fence installs, and nothing where they did not or the engine
/// could not be asked.
pub const NFTABLES_HELD: &str = "fence.nftables";

/// What the fence image's `fence nftables` answers where the container it ran in held
/// the rules a fence installs.
pub const HOLDS: &str = "held";

/// The file beneath the project directory holding the id of the group that owns the
/// engine's host's render devices, as the engine last answered it, and nothing where the
/// host has none or the engine could not be asked.
pub const RENDER_HELD: &str = "fence.render-group";

/// The file beneath the project directory holding each network of the project as the
/// engine last answered it, one to a line: its declared name, subnet, gateway and id.
pub const NETWORKS_HELD: &str = "fence.networks";

/// The argument the fence's program waits under for its network to be held, ahead of the
/// port the guard answers on and the program it then becomes.
pub const WAIT: &str = "wait";

/// What the waiting program is given as the port of a guard that answers on none.
pub const PORTLESS: &str = "-";

/// What the waiting program is given after the port of a guard that ends by refusing the
/// engine's own resolver, which it then waits for as well.
pub const LASTING: &str = "no-resolver";

/// What it is given in its place for any other.
pub const UNLASTING: &str = "-";

/// The argument the fence image answers under whether the network it runs in refuses the
/// engine's own resolver.
pub const RESOLVER: &str = "resolver";

/// What the last line a waiting program wrote starts with while its service is not started.
pub const NOT_STARTED: &str = "fence: not started";

/// The argument the fence image answers under whether the volume mounted at [`WAITING_IN`]
/// holds its very program.
pub const PROGRAM: &str = "program";

/// Where the volume holding the waiting program is mounted in each service it stands ahead
/// of, and what it fills from in the fence image.
pub const WAITING_IN: &str = lemonfiber_manifest::container::WAITING_IN;

/// The waiting program there.
pub const WAITING: &str = "/lemonfiber/fence";

/// The name the project declares that volume under.
pub const VOLUME: &str = "fence";

/// The file beneath the project directory holding the fence image whose program the engine
/// last showed the volume to hold, and nothing where it did not.
pub const PROGRAM_HELD: &str = "fence.program";

/// The file beneath the project directory holding how each image a waiting service runs
/// starts, by the image's digest, as the engine last answered.
pub const STARTS_HELD: &str = "fence.starts";

/// How many characters of a digest a volume's name carries.
const TOLD_APART: usize = 12;

/// What the name of every volume holding a waiting program in `project` starts with.
#[must_use]
pub fn volumes(project: &str) -> String {
    format!("{project}_{VOLUME}-")
}

/// The volume holding the waiting program of the fence `image` in `project`, named after its
/// digest, or none where the image is pinned by none.
#[must_use]
pub fn volume(project: &str, image: &str) -> Option<String> {
    let (_, digest) = image.rsplit_once("@sha256:")?;
    let told: String = digest.chars().take(TOLD_APART).collect();
    (told.len() == TOLD_APART).then(|| format!("{}{told}", volumes(project)))
}

/// The memory a fence is held to, in MiB.
pub const MEMORY_MIB: u32 = 32;

/// The memory a fence holds at rest, in MiB, which a form's estimate counts for each.
pub(crate) const AT_REST_MIB: u32 = 1;

/// The repository the image `reference` names is in: `reference` without its tag and digest.
#[must_use]
pub(crate) fn repository(reference: &str) -> &str {
    let named = reference.split('@').next().unwrap_or(reference);
    match named.rsplit_once(':') {
        Some((repository, tag)) if !tag.contains('/') => repository,
        _ => named,
    }
}

/// Each network of `topology` as the engine answers it once lemonfiber has created it, its
/// gateway the first address of its subnet, under its own name for an id.
#[must_use]
pub fn expected(topology: &Topology) -> BTreeMap<String, Answered> {
    topology
        .networks
        .iter()
        .filter_map(|(name, network)| {
            let (first, prefix) = network.subnet?;
            let [a, b, c, d] = first.octets();
            let answered = Answered {
                address: first.into(),
                prefix,
                gateway: [a, b, c, d.checked_add(1)?].into(),
                id: name.clone(),
            };
            Some((name.clone(), answered))
        })
        .collect()
}

/// The id of the fence `service` runs inside.
#[must_use]
pub fn of(service: &str) -> String {
    format!("{service}{SUFFIX}")
}

/// `host` as the fence reads it from [`HOST_ADDRESSES`]: each address, separated by a
/// comma.
#[must_use]
pub fn addresses(host: &[IpAddr]) -> String {
    host.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// The addresses `held` keeps, one to a line, or none at all where any line is not an
/// address: a list that cannot be read whole is not one a fence can be handed.
#[must_use]
pub fn kept(held: &str) -> Vec<IpAddr> {
    held.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.trim().parse::<IpAddr>())
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_default()
}

/// One network of the project as the engine answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    /// Its subnet's first address.
    pub address: IpAddr,
    /// How many leading bits of an address name the subnet.
    pub prefix: u8,
    /// The address the engine routes it through.
    pub gateway: IpAddr,
    /// The engine's id for it.
    pub id: String,
}

impl Answered {
    /// The network whose subnet is `subnet`, an address and a prefix length joined by `/`,
    /// routed through `gateway` inside it, under the engine's id `id`; nothing where
    /// either does not read so or `id` is empty or holds a space.
    #[must_use]
    pub fn of(subnet: &str, gateway: &str, id: &str) -> Option<Self> {
        let (address, prefix) = subnet.split_once('/')?;
        let answered = Self {
            address: address.parse().ok()?,
            prefix: prefix.parse().ok()?,
            gateway: gateway.parse().ok()?,
            id: id.to_owned(),
        };
        let readable = !id.is_empty() && !id.contains(char::is_whitespace);
        (readable
            && masked(answered.gateway, answered.prefix) == Some(answered.address)
            && masked(answered.address, answered.prefix) == Some(answered.address))
        .then_some(answered)
    }

    /// The network, as one line of [`NETWORKS_HELD`] under `declared`.
    #[must_use]
    pub fn line(&self, declared: &str) -> String {
        format!(
            "{declared} {}/{} {} {}\n",
            self.address, self.prefix, self.gateway, self.id
        )
    }

    /// The network as the fence reads it from [`NETWORKS`].
    fn handed(&self) -> String {
        format!(
            "{}/{}{GATEWAY_AFTER}{}",
            self.address, self.prefix, self.gateway
        )
    }
}

/// Each of `host`, the addresses of the engine's host, that a fence or an egress refusing
/// every range the check on a name refuses does not refuse already, and the loopback ones; all
/// of `host` where that leaves none, since neither starts handed no address. A link-local one
/// is of an interface the engine makes for a container, so a list of them changes as
/// containers come and go.
#[must_use]
pub(crate) fn outside(host: &[IpAddr]) -> Vec<IpAddr> {
    let kept: Vec<IpAddr> = host
        .iter()
        .filter(|address| address.is_loopback() || !lemonfiber_outward::internal(**address))
        .copied()
        .collect();
    if kept.is_empty() {
        host.to_vec()
    } else {
        kept
    }
}

/// Each address of the engine's host inside one of `networks`: the gateway of each, and each
/// of `host` in the subnet of one, once each in order.
#[must_use]
pub(crate) fn barred(host: &[IpAddr], networks: &[&Answered]) -> Vec<IpAddr> {
    networks
        .iter()
        .map(|network| network.gateway)
        .chain(
            host.iter()
                .filter(|address| {
                    networks
                        .iter()
                        .any(|network| masked(**address, network.prefix) == Some(network.address))
                })
                .copied(),
        )
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The networks `held` keeps, by declared name, leaving out each line that is not a
/// declared name, a subnet, a gateway inside it and an id.
#[must_use]
pub fn answered(held: &str) -> BTreeMap<String, Answered> {
    held.lines().filter_map(line).collect()
}

/// One line of [`NETWORKS_HELD`], where it reads whole.
fn line(line: &str) -> Option<(String, Answered)> {
    let mut words = line.split_whitespace();
    let (declared, subnet, gateway, id) =
        (words.next()?, words.next()?, words.next()?, words.next()?);
    if words.next().is_some() {
        return None;
    }
    Some((declared.to_owned(), Answered::of(subnet, gateway, id)?))
}

/// `address` with every bit past the first `prefix` cleared, where `prefix` fits its family.
fn masked(address: IpAddr, prefix: u8) -> Option<IpAddr> {
    match address {
        IpAddr::V4(one) if prefix <= 32 => {
            let kept = u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0);
            Some(IpAddr::V4((u32::from(one) & kept).into()))
        }
        IpAddr::V6(one) if prefix <= 128 => {
            let kept = u128::MAX.checked_shl(128 - u32::from(prefix)).unwrap_or(0);
            Some(IpAddr::V6((u128::from(one) & kept).into()))
        }
        _ => None,
    }
}

/// `networks` as the fence reads them from [`NETWORKS`]: each subnet and its gateway,
/// separated by a comma.
#[must_use]
pub fn networks<'a>(networks: impl IntoIterator<Item = &'a Answered>) -> String {
    networks
        .into_iter()
        .map(Answered::handed)
        .collect::<Vec<_>>()
        .join(",")
}

/// Whether `held` says the engine's containers held the rules a fence installs.
#[must_use]
pub fn holds(held: &str) -> bool {
    held.trim() == HOLDS
}

/// The group id `held` keeps, where it keeps one and nothing else.
#[must_use]
pub fn group(held: &str) -> Option<u32> {
    let held = held.trim();
    held.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| held.parse().ok())
        .flatten()
}

/// The rules a fence holds its service to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rules {
    /// Every private address and the host's own refused, as for a fenced service.
    Outward,
    /// Only what is inside the service's own networks passed, as for a service held inside
    /// the stack or a confined service publishing a port.
    Inward,
}

impl Rules {
    /// The rules the fence `network` declares holds its service to, where it declares one.
    pub(crate) const fn declared(network: &Network) -> Option<Self> {
        if network.internal {
            Some(Self::Inward)
        } else if network.fenced {
            Some(Self::Outward)
        } else {
            None
        }
    }

    /// The rules the fence of a service declaring `declared` holds it to, where it runs
    /// behind one: for one `publishing` a port while confined, on a network of its own, those
    /// holding it inside the stack whatever it declares, since that network routes off the
    /// host through its gateway.
    pub(crate) const fn holding(publishing: bool, declared: Option<Self>) -> Option<Self> {
        if publishing {
            Some(Self::Inward)
        } else {
            declared
        }
    }
}

/// Why no fence can be written for a service that runs behind one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfenced {
    /// Another service holds the id its fence would run under.
    Taken,
    /// This build's bundle pins no image for a fence to run.
    Unpinned,
    /// The engine's containers were not shown to hold the rules a fence installs.
    Unheld,
    /// The addresses of the engine's host are not known, so a fence could not refuse them.
    Unaddressed,
    /// The subnet and gateway of a network it is held inside could not be read from the
    /// engine, so a fence could not pass only what is inside them.
    Unread,
    /// The program that holds it back until its network is held is not known to stand whole
    /// in the volume it is mounted from.
    Unprogrammed,
    /// How its image starts could not be read from the engine, so nothing could be written
    /// ahead of it.
    Unstartable,
}

impl Unfenced {
    /// Whether it is for want of what the engine answers a run of the fence's image.
    pub(crate) const fn unanswered(self) -> bool {
        matches!(
            self,
            Self::Unheld | Self::Unaddressed | Self::Unprogrammed | Self::Unstartable
        )
    }

    /// Why `service` is not started, in words naming it.
    #[must_use]
    pub fn why(self, service: &str) -> String {
        match self {
            Self::Taken => format!(
                "{service} is fenced, and another service is named {}, the id its fence runs \
                 under",
                of(service)
            ),
            Self::Unpinned => format!(
                "{service} runs only in a network a fence's image closes or waits for, and this \
                 build's bundle pins none"
            ),
            Self::Unheld => format!(
                "{service} is fenced, and the engine's containers were not shown to hold the \
                 nftables rules its fence installs"
            ),
            Self::Unaddressed => format!(
                "{service} is fenced, and the addresses of the engine's host are not known, so \
                 its fence could not refuse them"
            ),
            Self::Unprogrammed => format!(
                "{service} runs inside another service's network, and the program that holds it \
                 back until that network is closed could not be put in place"
            ),
            Self::Unstartable => format!(
                "{service} runs inside another service's network, and the engine did not say how \
                 its image starts, so nothing could hold it back until that network is closed"
            ),
            Self::Unread => format!(
                "{service} is held inside the stack, and the subnet and gateway of a network it \
                 joins could not be read from the engine, so its fence could not pass only what \
                 is inside them"
            ),
        }
    }
}

#[cfg(test)]
mod tests;
