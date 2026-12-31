//! What the project's networks are derived from: every service it writes, every ask
//! settled between them, every link by name, and the service that guards the household's
//! streams.

use lemonfiber_contract::capabilities::dashboard::show;
use lemonfiber_contract::capabilities::library::curate;
use lemonfiber_contract::capabilities::proxy::front;
use lemonfiber_contract::capabilities::request::gate as request_gate;
use lemonfiber_contract::capabilities::stream::guard;
use lemonfiber_manifest::container::egressed::Egress;
use lemonfiber_manifest::container::{Network, Posture};
use lemonfiber_manifest::{Manifest, Service};

use crate::fence::Rules;
use crate::plugin::{Installed, Reached};
use crate::topology::{self, Guardless, Joins, Member, Named, Settled, Topology};
use crate::wiring::{settle, Chosen, Reaches};

/// One service, as its place on the networks needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Standing {
    /// Its id.
    pub(super) id: String,
    /// The service its networks are named for in its place, where it is the fence of one
    /// that declares none.
    pub(super) stands_for: Option<String>,
    /// Whether it is confined.
    pub(super) confined: bool,
    /// Whether it publishes a port of its own.
    pub(super) publishes: bool,
    /// The service whose network it runs inside, where it takes `via`.
    pub(super) inside: Option<String>,
    /// The upstream it fronts, where it is an adapter.
    pub(super) fronts: Option<String>,
    /// The rules the fence it declares holds it to, where it declares itself fenced or
    /// held inside the stack.
    pub(super) fence: Option<Rules>,
    /// The service of its own plugin it carries out of the machine, where it is its egress.
    pub(super) egress_for: Option<String>,
    /// The hosts outside the machine it reaches through the egress written beside it, where
    /// it declares them.
    pub(super) egress: Option<Egress>,
    /// The plugin whose one network of joined siblings it is on, where it declares `joins`
    /// or a sibling names it there.
    pub(super) siblings: Option<String>,
    /// Whether a sibling names it in `joins`.
    pub(super) joined: bool,
}

/// One service an egress is written beside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Egressed {
    /// The service.
    pub(super) service: String,
    /// The hosts outside the machine it declares.
    pub(super) egress: Egress,
    /// Its egress's id, or none where another service already holds it.
    pub(super) written: Option<String>,
    /// Whether, as the operator's settings stand, it carries its service to any host;
    /// no egress is written beside a service it carries to none.
    pub(super) carrying: bool,
}

/// One service a fence is written beside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Fenced {
    /// The service.
    pub(super) service: String,
    /// The rules its fence holds it to.
    pub(super) rules: Rules,
    /// Its fence's id, or none where another service already holds it.
    pub(super) fence: Option<String>,
}

/// One settled ask: what asked, the capability and the medium it asked of, and the service
/// it reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Ask {
    /// The service that asked.
    pub(super) asker: String,
    /// The capability it asked for.
    pub(super) capability: String,
    /// The medium it narrowed the ask to, where it named one.
    pub(super) files: Option<String>,
    /// The service the ask reaches.
    pub(super) reached: String,
}

/// Everything the derivation reads, owned.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Inputs {
    /// Every service the project writes.
    pub(super) members: Vec<Standing>,
    /// Every settled ask a service on the networks makes.
    pub(super) asks: Vec<Ask>,
    /// Every link by name, as the service that reaches and the one it names.
    pub(super) links: Vec<(String, String)>,
    /// The service that fills `stream.guard`, where one does.
    pub(super) guard: Option<String>,
    /// Whether the pass service runs beside the guard.
    pub(super) pass: bool,
    /// Each service run behind a fence, the rules its fence holds it to, and the fence it
    /// runs inside, or none where another service already holds that fence's id.
    pub(super) fenced: Vec<Fenced>,
    /// Each service declaring egress, the id of its egress or none where another service
    /// already holds that id, and whether it carries the service to any host; no egress is
    /// written beside one that carries it to none.
    pub(super) egressed: Vec<Egressed>,
    /// Each service held back for want of the guard it runs inside the network of.
    pub(super) guardless: Vec<Guardless>,
}

impl Inputs {
    /// The networks these inputs derive.
    pub(super) fn topology(&self) -> Topology {
        let members: Vec<Member<'_>> = self
            .members
            .iter()
            .filter(|standing| self.guardless.iter().all(|one| one.service != standing.id))
            .map(|standing| Member {
                id: &standing.id,
                stands_for: standing.stands_for.as_deref(),
                confined: standing.confined,
                publishes: standing.publishes,
                inside: standing.inside.as_deref(),
                fronts: standing.fronts.as_deref(),
                egress_for: standing.egress_for.as_deref(),
                egressed: standing.egress.is_some(),
                joins: Joins::of(standing.siblings.as_deref(), standing.joined),
            })
            .collect();
        let asks: Vec<Settled<'_>> = self
            .asks
            .iter()
            .map(|ask| Settled {
                asker: &ask.asker,
                capability: &ask.capability,
                reached: &ask.reached,
            })
            .collect();
        let links: Vec<Named<'_>> = self.links.iter().map(|(by, to)| Named { by, to }).collect();
        topology::derived(&members, &asks, &links, self.guard.as_deref(), self.pass)
            .withholding(self.guardless.clone())
    }
}

/// The inputs `manifest`'s services and `installed`'s, wired as `chosen` settles them,
/// come to, with the pass service among them where `pass` is pinned and a guard is filled.
pub(super) fn read(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
    pass: bool,
    setting: &dyn Fn(&str) -> Option<String>,
) -> Inputs {
    let fill = |capability: &str| filler(manifest, installed, chosen, capability);
    let settled = settle(manifest, installed, chosen);
    let vias = vias(manifest, installed);
    let inside = |id: &str| inside(installed, &settled, &vias, id);
    let mut members: Vec<Standing> = written(manifest, installed)
        .map(|service| Standing {
            id: service.id.clone(),
            stands_for: None,
            confined: service.posture == Posture::Confined,
            publishes: super::entry::stack_publishes(service),
            inside: inside(&service.id),
            fronts: None,
            fence: service.network.as_ref().and_then(Rules::declared),
            egress_for: None,
            egress: service.egress.clone(),
            siblings: None,
            joined: false,
        })
        .chain(
            installed
                .iter()
                .flat_map(|one| one.services.iter().map(move |placed| (one, placed)))
                .map(|(one, placed)| Standing {
                    id: placed.service.clone(),
                    stands_for: None,
                    confined: placed.fields.posture == Posture::Confined,
                    publishes: placed.publishes(),
                    inside: placed
                        .inside()
                        .map(str::to_owned)
                        .or_else(|| inside(&placed.service)),
                    fronts: placed.fronts.clone(),
                    fence: placed.fields.network.as_ref().and_then(Rules::declared),
                    egress_for: placed
                        .fields
                        .network
                        .as_ref()
                        .and_then(Network::egress_for)
                        .map(str::to_owned),
                    egress: placed.fields.egress.clone(),
                    siblings: joining::siblings(one, &placed.service),
                    joined: joining::named(one, &placed.service),
                }),
        )
        .collect();
    holding::hosted(&mut members);
    let fenced = holding::fences(&mut members);
    let egressed = holding::egresses(&mut members, setting);
    holding::hosted(&mut members);
    let guard = fill(guard::CAPABILITY);
    let pass = pass && guard.is_some() && !pass_taken(manifest, installed);
    if pass {
        members.push(Standing {
            id: crate::pass::SERVICE.to_owned(),
            stands_for: None,
            confined: true,
            publishes: false,
            inside: None,
            fronts: None,
            fence: None,
            egress_for: None,
            egress: None,
            siblings: None,
            joined: false,
        });
    }
    let guardless = guardless(&settled, &vias);
    let (mut asks, links) = joined(settled, &vias);
    asks.extend(fronted(installed, fill(front::CAPABILITY)));
    if let Some(page) = fill(show::CAPABILITY) {
        let checked: Vec<String> = showing::checked(manifest, installed, chosen)
            .into_iter()
            .filter(|id| members.iter().any(|member| member.id == *id))
            .collect();
        asks = showing::joining(asks, checked, &page);
    }
    Inputs {
        members,
        asks,
        links,
        guard,
        pass,
        fenced,
        egressed,
        guardless,
    }
}

/// Each service of the stack and of `installed` that runs inside the network of the filler
/// of a capability, with that capability.
fn vias<'a>(manifest: &'a Manifest, installed: &'a [Installed]) -> Vec<(&'a str, &'a str)> {
    written(manifest, installed)
        .filter_map(|service| {
            let via = service.network.as_ref().and_then(Network::via)?;
            Some((service.id.as_str(), via))
        })
        .chain(
            installed
                .iter()
                .flat_map(|one| &one.services)
                .filter_map(|placed| {
                    let via = placed.fields.network.as_ref().and_then(Network::via)?;
                    Some((placed.service.as_str(), via))
                }),
        )
        .collect()
}

/// Where `id` runs inside, as `vias` says it does: the one service its ask of that
/// capability settled on, or the upstream that service fronts where it is an adapter.
fn inside(
    installed: &[Installed],
    settled: &[crate::wiring::Wired],
    vias: &[(&str, &str)],
    id: &str,
) -> Option<String> {
    let (_, via) = vias.iter().find(|(service, _)| *service == id)?;
    settled.iter().find_map(|wired| match &wired.reaches {
        Reaches::Asked {
            capability,
            services,
            ..
        } if wired.by == id && capability == via => match services.as_slice() {
            [one] => Some(upstream_of(installed, one)),
            _ => None,
        },
        _ => None,
    })
}

/// Each service `vias` runs inside the network of a guard whose ask, as `settled` settles
/// it, reaches no one service, with every service that can be chosen to fill it: not where
/// the operator chose that nothing fills it.
fn guardless(settled: &[crate::wiring::Wired], vias: &[(&str, &str)]) -> Vec<Guardless> {
    vias.iter()
        .filter_map(|&(service, via)| {
            let ask = settled.iter().find_map(|wired| match &wired.reaches {
                Reaches::Asked {
                    capability,
                    services,
                    settled,
                    origins,
                    ..
                } if wired.by == service && capability == via => Some((services, settled, origins)),
                _ => None,
            });
            let origins = match ask {
                Some((_, crate::wiring::Settled::Declined { .. }, _)) => return None,
                Some((services, _, _)) if services.len() == 1 => return None,
                Some((_, _, origins)) => Some(origins),
                None => None,
            };
            Some(Guardless {
                service: service.to_owned(),
                capability: via.to_owned(),
                candidates: origins
                    .into_iter()
                    .flat_map(std::collections::BTreeMap::keys)
                    .cloned()
                    .collect(),
            })
        })
        .collect()
}

/// Each settled ask as a network its asker joins, but the ask of the capability a
/// service runs inside the network of, a curator asked of by a service that asks for the
/// request gate, which has no other path to one whether or not a gate stands here, and each
/// link by name.
fn joined(
    settled: Vec<crate::wiring::Wired>,
    vias: &[(&str, &str)],
) -> (Vec<Ask>, Vec<(String, String)>) {
    let gated: Vec<String> = settled
        .iter()
        .filter(|wired| {
            matches!(
                &wired.reaches,
                Reaches::Asked { capability, .. } if capability == request_gate::CAPABILITY
            )
        })
        .map(|wired| wired.by.clone())
        .collect();
    let mut asks = Vec::new();
    let mut links = Vec::new();
    for wired in settled
        .into_iter()
        .filter(|wired| !crate::wiring::asked_by_the_core(wired))
    {
        match wired.reaches {
            Reaches::Asked { capability, .. }
                if capability == curate::CAPABILITY && gated.contains(&wired.by) => {}
            Reaches::Asked {
                capability,
                services,
                files,
                ..
            } if !vias.contains(&(wired.by.as_str(), capability.as_str())) => {
                asks.extend(services.into_iter().map(|reached| Ask {
                    asker: wired.by.clone(),
                    capability: capability.clone(),
                    files: files.clone(),
                    reached,
                }));
            }
            Reaches::Asked { .. } => {}
            Reaches::ByName { service, .. } => links.push((wired.by, service)),
        }
    }
    (asks, links)
}

/// Whether a service of the stack or of a plugin holds the id the pass service runs
/// under, which leaves the pass service out rather than written over it.
pub(crate) fn pass_taken(manifest: &Manifest, installed: &[Installed]) -> bool {
    written(manifest, installed)
        .map(|service| service.id.as_str())
        .chain(
            installed
                .iter()
                .flat_map(|one| &one.services)
                .map(|placed| placed.service.as_str()),
        )
        .any(|id| id == crate::pass::SERVICE)
}

/// The ask of `proxy.front` each plugin service the household reaches at a hostname makes
/// of `proxy`, the service that fills it.
fn fronted(installed: &[Installed], proxy: Option<String>) -> Vec<Ask> {
    let Some(proxy) = proxy else {
        return Vec::new();
    };
    installed
        .iter()
        .flat_map(|one| &one.services)
        .filter(|placed| {
            matches!(
                placed.reached,
                Some(Reached::Household { .. } | Reached::Proxied { .. })
            )
        })
        .map(|placed| Ask {
            asker: placed.service.clone(),
            capability: front::CAPABILITY.to_owned(),
            files: None,
            reached: proxy.clone(),
        })
        .collect()
}

/// Every stack service lemonfiber runs: all but those the host's own service manager
/// runs.
pub(crate) fn declared(manifest: &Manifest) -> impl Iterator<Item = &Service> {
    manifest
        .services
        .iter()
        .filter(|service| !service.host_managed)
}

/// Every stack service the project writes an entry for: each lemonfiber runs but one whose
/// id a service of `installed` holds, since the project holds one service under an id.
pub(crate) fn written<'a>(
    manifest: &'a Manifest,
    installed: &'a [Installed],
) -> impl Iterator<Item = &'a Service> {
    written_trusting(manifest, installed, crate::plugin::first_party::TRUSTED).filter(
        move |service| {
            installed
                .iter()
                .flat_map(|one| &one.services)
                .all(|placed| placed.service != service.id)
        },
    )
}

/// Every stack service lemonfiber runs but one a plugin `trusted` names runs in the place
/// of.
pub(crate) fn written_trusting<'a>(
    manifest: &'a Manifest,
    installed: &'a [Installed],
    trusted: &'a [crate::plugin::first_party::FirstParty],
) -> impl Iterator<Item = &'a Service> {
    declared(manifest).filter(move |service| moving(installed, &service.id, trusted).is_none())
}

/// Whether one of `installed` has moved in place of the stack's service `service`: a
/// part's service taking its id, the one kind of service that stands in for the stack's,
/// so no other plugin can put the stack's service out by naming it.
pub(crate) fn moved_in_place(installed: &[Installed], service: &str) -> bool {
    moving(installed, service, crate::plugin::first_party::TRUSTED).is_some()
}

/// The plugin of `installed` that has moved in place of the stack's service `service`, as
/// [`crate::plugin::first_party::stands_for`] reads its record against `trusted`: its copy
/// may be another than the one `trusted` pins.
pub(crate) fn moving<'a>(
    installed: &'a [Installed],
    service: &str,
    trusted: &[crate::plugin::first_party::FirstParty],
) -> Option<&'a Installed> {
    installed
        .iter()
        .find(|one| crate::plugin::first_party::stands_for(trusted, one, service))
}

/// The one service that fills `capability`: none where the operator declined it,
/// the only claimant, and among several the operator's choice where it names one of them
/// and the stack's otherwise. An adapter's place is its upstream's, so a capability an
/// adapter fills is held by the service it fronts.
pub(crate) fn filler(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
    capability: &str,
) -> Option<String> {
    if chosen.declines(capability) {
        return None;
    }
    let claimants: Vec<(String, Option<String>)> = written(manifest, installed)
        .filter(|service| claims(&service.provides, capability))
        .map(|service| (service.id.clone(), None))
        .chain(
            installed
                .iter()
                .flat_map(|one| &one.services)
                .filter(|placed| claims(&placed.provides, capability))
                .map(|placed| (placed.service.clone(), placed.fronts.clone())),
        )
        .collect();
    let picked = match claimants.as_slice() {
        [one] => one,
        several => {
            let trusted = crate::plugin::first_party::TRUSTED;
            let names: Vec<String> = several.iter().map(|(id, _)| id.clone()).collect();
            let choice =
                crate::wiring::choice(manifest, (installed, trusted), chosen, capability, &names)?;
            several.iter().find(|(id, _)| *id == choice)?
        }
    };
    Some(picked.1.clone().unwrap_or_else(|| picked.0.clone()))
}

/// Whether a service's list of what it provides names `capability`.
fn claims(provides: &[String], capability: &str) -> bool {
    provides.iter().any(|named| named == capability)
}

/// Where an ask settled on `service` is held: the upstream `service` fronts where it is an
/// adapter, and `service` itself otherwise.
fn upstream_of(installed: &[Installed], service: &str) -> String {
    installed
        .iter()
        .flat_map(|one| &one.services)
        .find(|placed| placed.service == service)
        .and_then(|placed| placed.fronts.clone())
        .unwrap_or_else(|| service.to_owned())
}

mod holding;
mod joining;
mod showing;

#[cfg(test)]
mod tests;
