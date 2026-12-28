//! Every network of the generated project and every service's place on it, derived
//! from the settled asks between capabilities and the stack's links by name.
//!
//! A pure function of what it is handed: no manifest names a network, a subnet or an
//! address, so nothing here is read from one.

use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::proxy::front;

mod letting;
mod subnets;

pub use letting::Core;
pub use subnets::{PREFIX, RANGE};

/// A block of addresses, as its first address and its prefix length.
pub type Block = (Ipv4Addr, u8);

/// The block `written` names, an address and a prefix length joined by `/`, where it
/// reads whole.
#[must_use]
pub fn block(written: &str) -> Option<Block> {
    let (address, prefix) = written.split_once('/')?;
    Some((address.parse().ok()?, prefix.parse().ok()?))
}

/// A subnet lemonfiber holds, and the part of it the engine hands out, which holds no
/// fixed address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subnet {
    /// The whole subnet.
    pub whole: Block,
    /// The part the engine hands out.
    pub handed_out: Block,
}

/// The subnet the guarded door and the proxy share, on the door's ask of `proxy.front`.
const PROXY_SUBNET: Subnet = Subnet {
    whole: (Ipv4Addr::new(10, 80, 96, 0), 28),
    handed_out: (Ipv4Addr::new(10, 80, 96, 8), 29),
};

/// The door's fixed address on its ask of `proxy.front`, the one the proxy reaches.
pub const DOOR_ON_PROXY: Ipv4Addr = Ipv4Addr::new(10, 80, 96, 2);

/// The proxy's fixed address there, the one proxy the door trusts to name a client.
pub const PROXY_ON_PROXY: Ipv4Addr = Ipv4Addr::new(10, 80, 96, 3);

/// The subnet the guarded door and the media server share, on the door's ask of
/// `media.serve`.
const MEDIA_SUBNET: Subnet = Subnet {
    whole: (Ipv4Addr::new(10, 80, 96, 16), 28),
    handed_out: (Ipv4Addr::new(10, 80, 96, 24), 29),
};

/// The door's fixed address on its ask of `media.serve`, the one proxy the media server
/// trusts to name a client.
pub const DOOR_ON_MEDIA: Ipv4Addr = Ipv4Addr::new(10, 80, 96, 18);

/// The subnet the pass service and the guard share, which nothing else joins.
const PASS_SUBNET: Subnet = Subnet {
    whole: (Ipv4Addr::new(10, 80, 96, 32), 28),
    handed_out: (Ipv4Addr::new(10, 80, 96, 40), 29),
};

/// The pass service's fixed address there, the one it answers at and the guard asks.
pub const PASS_ON_PASS: Ipv4Addr = Ipv4Addr::new(10, 80, 96, 34);

/// One service, as its place on the project's networks needs it.
#[derive(Debug, Clone, Copy)]
pub struct Member<'a> {
    /// Its id.
    pub id: &'a str,
    /// The service its networks are named for in its place, where it is the fence of a
    /// service that joins the same networks without one.
    pub stands_for: Option<&'a str>,
    /// Whether it is confined.
    pub confined: bool,
    /// Whether it publishes a port.
    pub publishes: bool,
    /// The service whose network it runs inside, where it takes `via`.
    pub inside: Option<&'a str>,
    /// The upstream it fronts, where it is an adapter.
    pub fronts: Option<&'a str>,
    /// The service of its own plugin it carries out of the machine, where it is its egress.
    pub egress_for: Option<&'a str>,
    /// Whether it reaches outside the machine only through the egress written beside it,
    /// which leaves it no route off the host whatever its posture.
    pub egressed: bool,
    /// Whether it is a fence the operator lets a service behind it reach the core through,
    /// which gives it a route off the host whatever its posture.
    pub core: Core,
    /// Where it stands on its plugin's one network of joined siblings.
    pub joins: Joins<'a>,
}

impl Member<'_> {
    /// Whether the network carrying its ports translates its addresses off the host: an
    /// egress's does, a fence's opened to the core does, and an unconfined service's unless it
    /// declares egress or is a joined sibling.
    const fn translated(&self) -> bool {
        (!self.confined && !self.egressed && !self.joins.joined())
            || self.egress_for.is_some()
            || self.core.let_through()
    }
}

/// Where a service stands on its plugin's one network of joined siblings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joins<'a> {
    /// It is on no such network.
    Apart,
    /// It declares `joins`, and is on the network of this plugin.
    Joining(&'a str),
    /// A sibling names it in `joins`: it is on the network of this plugin alone, with no
    /// network of its own and no route off the host whatever its posture.
    Joined(&'a str),
}

impl<'a> Joins<'a> {
    /// Where a service of `plugin` stands, where it is on that plugin's network of joined
    /// siblings, `joined` where a sibling names it.
    #[must_use]
    pub const fn of(plugin: Option<&'a str>, joined: bool) -> Self {
        match (plugin, joined) {
            (None, _) => Self::Apart,
            (Some(plugin), false) => Self::Joining(plugin),
            (Some(plugin), true) => Self::Joined(plugin),
        }
    }

    /// The plugin whose network it is on, where it is on one.
    const fn plugin(self) -> Option<&'a str> {
        match self {
            Self::Apart => None,
            Self::Joining(plugin) | Self::Joined(plugin) => Some(plugin),
        }
    }

    /// Whether a sibling names it in `joins`.
    const fn joined(self) -> bool {
        matches!(self, Self::Joined(_))
    }
}

/// One settled ask: who asks, for what, and which service it reaches.
#[derive(Debug, Clone, Copy)]
pub struct Settled<'a> {
    /// The asking service.
    pub asker: &'a str,
    /// The capability asked for.
    pub capability: &'a str,
    /// The service the ask reaches.
    pub reached: &'a str,
}

/// One link by name: a service reaching another by its id.
#[derive(Debug, Clone, Copy)]
pub struct Named<'a> {
    /// The service that reaches.
    pub by: &'a str,
    /// The service it names.
    pub to: &'a str,
}

/// One network of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    /// Whether it has no route off the host.
    pub internal: bool,
    /// Whether it translates addresses off the host, where it has a route.
    pub masquerade: bool,
    /// Its fixed subnet, where it carries a fixed address.
    pub fixed: Option<Subnet>,
    /// Its subnet, which the engine draws from none of its own pools.
    pub subnet: Option<Block>,
}

/// Where one service is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placed {
    /// On these networks, each with its fixed address where it holds one.
    On(BTreeMap<String, Option<Ipv4Addr>>),
    /// Inside this service's network, with none of its own.
    Inside(String),
    /// On no network at all.
    Nowhere,
}

impl Placed {
    /// The networks it is on, each with its fixed address where it holds one, where it is
    /// on networks of its own.
    #[must_use]
    pub const fn on(&self) -> Option<&BTreeMap<String, Option<Ipv4Addr>>> {
        match self {
            Self::On(on) => Some(on),
            Self::Inside(_) | Self::Nowhere => None,
        }
    }
}

/// The whole project's networks and every service's place on them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Topology {
    /// Every network, by name.
    pub networks: BTreeMap<String, Network>,
    /// Every service's place, by id.
    pub placed: BTreeMap<String, Placed>,
}

impl Topology {
    /// The service whose network namespace `id` runs in, at the end of each service it is
    /// placed inside, where it is placed inside another: a fence, where the chain is held
    /// by one, which every service in that chain is started and restarted with.
    #[must_use]
    pub fn namespace(&self, id: &str) -> Option<&str> {
        let Some(Placed::Inside(host)) = self.placed.get(id) else {
            return None;
        };
        let mut at = host.as_str();
        for _ in 0..self.placed.len() {
            match self.placed.get(at) {
                Some(Placed::Inside(next)) => at = next.as_str(),
                _ => break,
            }
        }
        Some(at)
    }

    /// These networks with each that `held` names, by its name, kept on the subnet the
    /// engine holds it at where that is still a free slot of [`RANGE`], and every other
    /// given a free slot counting on from the one its name gives.
    #[must_use]
    pub fn holding(mut self, held: &BTreeMap<String, Block>) -> Self {
        subnets::assigned(&mut self.networks, held);
        self
    }

    /// The address the guard holds on the network of its ask of `media.serve`, the one
    /// proxy the media server trusts to name a client, where something guards the
    /// household's streams there.
    #[must_use]
    pub fn guard_on_media(&self) -> Option<Ipv4Addr> {
        self.placed
            .values()
            .any(|placed| {
                matches!(placed, Placed::On(on) if on.values().any(|held| *held == Some(DOOR_ON_MEDIA)))
            })
            .then_some(DOOR_ON_MEDIA)
    }

    /// Every other service `id` reaches by name within the stack: each on a network `id` is
    /// on, and each running inside `id` or inside one of those, by id.
    #[must_use]
    pub fn beside(&self, id: &str) -> BTreeSet<String> {
        let Some(Placed::On(own)) = self.placed.get(id) else {
            return BTreeSet::new();
        };
        let sharing = |other: &str| {
            other == id
                || self
                    .placed
                    .get(other)
                    .and_then(Placed::on)
                    .is_some_and(|on| on.keys().any(|network| own.contains_key(network)))
        };
        self.placed
            .iter()
            .filter(|(other, placed)| {
                other.as_str() != id
                    && match placed {
                        Placed::On(_) => sharing(other),
                        Placed::Inside(_) => self.namespace(other).is_some_and(sharing),
                        Placed::Nowhere => false,
                    }
            })
            .map(|(other, _)| other.clone())
            .collect()
    }

    /// Where the guard asks the pass service about a pass, where the project runs one.
    #[must_use]
    pub fn pass(&self) -> Option<std::net::SocketAddr> {
        let Some(Placed::On(on)) = self.placed.get(crate::pass::SERVICE) else {
            return None;
        };
        on.values()
            .any(|held| *held == Some(PASS_ON_PASS))
            .then(|| std::net::SocketAddr::from((PASS_ON_PASS, crate::pass::PORT)))
    }
}

/// The service whose network `id` runs on among `members`: the one at the end of each it
/// runs inside, and itself where it runs inside none.
fn host_of(members: &[Member<'_>], id: &str) -> String {
    let inside = |id: &str| members.iter().find(|member| member.id == id)?.inside;
    let mut at = id;
    for _ in members {
        match inside(at) {
            Some(host) => at = host,
            None => break,
        }
    }
    at.to_owned()
}

/// The name the networks of `id`, one of `members`, carry: that of the service it stands
/// for, and its own where it stands for none.
fn called(members: &[Member<'_>], id: &str) -> String {
    members
        .iter()
        .find(|member| member.id == id)
        .and_then(|member| member.stands_for)
        .unwrap_or(id)
        .to_owned()
}

/// The networks `members` need for `asks` and `links`, `guard` being the service that
/// fills `stream.guard` and `pass` whether the pass service runs beside it.
#[must_use]
pub fn derived(
    members: &[Member<'_>],
    asks: &[Settled<'_>],
    links: &[Named<'_>],
    guard: Option<&str>,
    pass: bool,
) -> Topology {
    let host = |id: &str| host_of(members, id);
    let called = |id: &str| called(members, id);
    let mut networks = BTreeMap::new();
    let mut on: BTreeMap<String, BTreeMap<String, Option<Ipv4Addr>>> = BTreeMap::new();
    let mut join = |network: &str, id: &str, address: Option<Ipv4Addr>| {
        on.entry(id.to_owned())
            .or_default()
            .insert(network.to_owned(), address);
    };
    for member in members.iter().filter(|member| member.inside.is_none()) {
        if !member.joins.joined() && (member.publishes || member.translated()) {
            let name = named(&["own", &called(member.id)]);
            networks.insert(
                name.clone(),
                Network {
                    internal: false,
                    masquerade: member.translated(),
                    fixed: None,
                    subnet: None,
                },
            );
            join(&name, member.id, None);
        }
        if let Some(carried) = member.egress_for {
            let name = named(&["egress", &called(&host(carried)), &called(member.id)]);
            networks.insert(name.clone(), internal(None));
            join(&name, member.id, None);
            join(&name, &host(carried), None);
        }
        if let Some(upstream) = member.fronts {
            let name = named(&["front", &called(member.id)]);
            networks.insert(name.clone(), internal(None));
            join(&name, member.id, None);
            join(&name, &host(upstream), None);
        }
    }
    for (plugin, id) in members
        .iter()
        .filter_map(|member| member.joins.plugin().map(|plugin| (plugin, member.id)))
    {
        let name = named(&["joins", plugin]);
        networks.insert(name.clone(), internal(None));
        join(&name, &host(id), None);
    }
    let guard = guard.map(&host);
    let settled: BTreeSet<(String, &str, String)> = asks
        .iter()
        .map(|ask| (host(ask.asker), ask.capability, host(ask.reached)))
        .collect();
    for ask in asks {
        let (asker, reached) = (host(ask.asker), host(ask.reached));
        if asker == reached {
            continue;
        }
        if let Some(upstream) = fronted_beside(members, ask, &settled, &host) {
            join(
                &named(&["ask", &called(&asker), ask.capability, &called(&upstream)]),
                &reached,
                None,
            );
            continue;
        }
        let name = named(&["ask", &called(&asker), ask.capability, &called(&reached)]);
        let fixed = fixing(guard.as_deref(), &asker, ask.capability);
        networks.insert(name.clone(), internal(fixed.map(|fixed| fixed.subnet)));
        join(&name, &asker, fixed.map(|fixed| fixed.asker));
        join(&name, &reached, fixed.and_then(|fixed| fixed.reached));
        if fixed.is_some_and(|fixed| fixed.past_an_adapter) {
            if let Some(upstream) = fronted(members, ask.reached, &host) {
                join(&name, &upstream, None);
            }
        }
    }
    if let Some(guard) = guard.as_deref().filter(|_| pass) {
        let name = named(&["pass", &called(guard)]);
        networks.insert(name.clone(), internal(Some(PASS_SUBNET)));
        join(&name, crate::pass::SERVICE, Some(PASS_ON_PASS));
        join(&name, guard, None);
    }
    for link in links {
        let (by, to) = (host(link.by), host(link.to));
        if by == to {
            continue;
        }
        let name = named(&["link", &called(&by), &called(&to)]);
        networks.insert(name.clone(), internal(None));
        join(&name, &by, None);
        join(&name, &to, None);
    }
    subnets::assigned(&mut networks, &BTreeMap::new());
    Topology {
        networks,
        placed: placed_of(members, on),
    }
}

/// Where each member runs: on the networks it joins, inside another's, or on none.
fn placed_of(
    members: &[Member<'_>],
    on: BTreeMap<String, BTreeMap<String, Option<Ipv4Addr>>>,
) -> BTreeMap<String, Placed> {
    let mut placed: BTreeMap<String, Placed> = on
        .into_iter()
        .map(|(id, on)| (id, Placed::On(on)))
        .collect();
    for member in members {
        match member.inside {
            Some(inside) => {
                placed.insert(member.id.to_owned(), Placed::Inside(inside.to_owned()));
            }
            None => {
                placed
                    .entry(member.id.to_owned())
                    .or_insert(Placed::Nowhere);
            }
        }
    }
    placed
}

/// The upstream the service `reached` fronts, where it is an adapter.
fn fronted(members: &[Member<'_>], reached: &str, host: &dyn Fn(&str) -> String) -> Option<String> {
    members
        .iter()
        .find(|member| member.id == reached)
        .and_then(|member| member.fronts)
        .map(host)
}

/// The upstream of the adapter `ask` reaches, where the same asker's ask of the same
/// capability reaches that upstream too: the one network both are joined on, so an ask
/// holding a fixed subnet holds it once.
fn fronted_beside(
    members: &[Member<'_>],
    ask: &Settled<'_>,
    settled: &BTreeSet<(String, &str, String)>,
    host: &dyn Fn(&str) -> String,
) -> Option<String> {
    let upstream = fronted(members, ask.reached, host)?;
    settled
        .contains(&(host(ask.asker), ask.capability, upstream.clone()))
        .then_some(upstream)
}

/// The fixed subnet and addresses one ask's network carries.
#[derive(Debug, Clone, Copy)]
struct Fixing {
    /// The subnet.
    subnet: Subnet,
    /// The asker's address.
    asker: Ipv4Addr,
    /// The reached service's address, where it holds one.
    reached: Option<Ipv4Addr>,
    /// Whether the asker reaches the upstream of an adapter the ask reaches as well, which
    /// joins the same network.
    past_an_adapter: bool,
}

/// What an ask's network fixes: the door's asks of the proxy and of the media server,
/// and nothing else.
fn fixing(guard: Option<&str>, asker: &str, capability: &str) -> Option<Fixing> {
    if guard != Some(asker) {
        return None;
    }
    match capability {
        front::CAPABILITY => Some(Fixing {
            subnet: PROXY_SUBNET,
            asker: DOOR_ON_PROXY,
            reached: Some(PROXY_ON_PROXY),
            past_an_adapter: false,
        }),
        serve::CAPABILITY => Some(Fixing {
            subnet: MEDIA_SUBNET,
            asker: DOOR_ON_MEDIA,
            reached: None,
            past_an_adapter: true,
        }),
        _ => None,
    }
}

/// A network with no route off the host.
const fn internal(fixed: Option<Subnet>) -> Network {
    Network {
        internal: true,
        masquerade: false,
        fixed,
        subnet: None,
    }
}

/// What separates the parts of a network's name, which no part can hold once escaped.
const SEPARATOR: &str = "__";

/// What a character outside the plain set is escaped with, followed by its code.
const ESCAPE: char = '_';

/// A network's name from its parts: each kept where it is lower-case letters, digits,
/// `.` and `-`, every other character escaped, and the parts joined by [`SEPARATOR`], so
/// two different tuples never spell one name.
fn named(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|part| {
            part.chars()
                .map(|letter| {
                    if letter.is_ascii_lowercase()
                        || letter.is_ascii_digit()
                        || letter == '.'
                        || letter == '-'
                    {
                        letter.to_string()
                    } else {
                        format!("{ESCAPE}{:x}{ESCAPE}", u32::from(letter))
                    }
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(SEPARATOR)
}

#[cfg(test)]
mod tests;
