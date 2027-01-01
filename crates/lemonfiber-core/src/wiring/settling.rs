//! What each link comes to, given everything on the machine that claims what it asks.
//!
//! **Everything that claims it means everything installed**, the stack's own services
//! and every installed plugin's alike. A plugin's service that claims what the stack
//! asks for is a candidate on the same terms as a bundled one, and where there is more
//! than one candidate the ask is contested and refused until somebody chooses — never
//! settled by install order, precedence or recency. Reading the stack alone would
//! settle that contest in the stack's favour by leaving the plugin out, which is
//! resolving it by precedence with the precedence hidden.
//!
//! **And each candidate says where it came from.** Every claimant is named beside its
//! origin in the answer, so an operator reading a contest, or a wiring a plugin fills,
//! reads which of the names is not the stack's in the same place as the names.

use std::collections::BTreeMap;

use lemonfiber_manifest::{Manifest, Wiring};

use crate::filling::{
    ASKED_BY_THE_CORE, ASKED_OF_EACH_BY_THE_CORE, Claimant, Filling, Shown, fills,
};
use crate::origin::Origin;
use crate::plugin::first_party::FirstParty;
use crate::plugin::{Asking, Installed, Placed};

use super::choosing::{settled_on, stacks};
use super::{Chosen, Reaches, Settled, Unfilled, Whose, Wired};

/// Everything installed that claims a capability: the stack's services in declaration
/// order, but one an installed service has moved in place of, then each installed
/// plugin's in the order the record holds them.
///
/// `Claimed` for both. A declaration is what the manifest holds and running a probe is
/// a separate act; a plugin's declaration has already been held to its demonstrations
/// before it could be installed, and the stack's is read as it always was.
pub(super) fn claimants(
    manifest: &Manifest,
    installed: &[Installed],
    (capability, narrowed_to): (&str, &[&str]),
    trusted: &[FirstParty],
) -> Vec<Claimant> {
    let filing = |media: &[String]| {
        narrowed_to.is_empty() || media.iter().any(|one| narrowed_to.contains(&one.as_str()))
    };
    let bundled = manifest
        .services
        .iter()
        .filter(|service| service.provides.iter().any(|named| named == capability))
        .filter(|service| filing(&service.media_types))
        .filter(|service| crate::project::moving(installed, &service.id, trusted).is_none())
        .map(|service| Claimant {
            service: service.id.clone(),
            plugin: None,
            shown: Shown::Claimed,
        });
    let brought = installed.iter().flat_map(|one| {
        one.services
            .iter()
            .filter(|placed| placed.provides.iter().any(|named| named == capability))
            .filter(|placed| filing(&one.upstream_of(placed).unwrap_or(placed).media_types))
            .map(|placed| Claimant {
                service: placed.service.clone(),
                plugin: Some(one.plugin.clone()),
                shown: Shown::Claimed,
            })
    });
    bundled.chain(brought).collect()
}

/// Where each claimant came from, keyed by the service it is.
fn origins(held: &[Claimant]) -> BTreeMap<String, Origin> {
    held.iter()
        .map(|one| {
            (
                one.service.clone(),
                one.plugin
                    .clone()
                    .map_or(Origin::Bundled, |named| Origin::Plugin { named }),
            )
        })
        .collect()
}

/// What one ask comes to, given its claimants and whatever has been chosen among
/// everything `installed`, `trusted` holding the plugins that are first-party: a curator
/// the operator chose stands in for every claimant [`super::curating::passed_over`] names,
/// which the ask then reaches in no case.
fn asked(
    (manifest, wiring): (&Manifest, &Wiring),
    capability: &str,
    held: &[Claimant],
    chosen: &Chosen,
    (installed, trusted): (&[Installed], &[FirstParty]),
) -> (Vec<String>, Settled) {
    let names: Vec<String> = held.iter().map(|one| one.service.clone()).collect();
    if chosen.declines(capability) {
        return (Vec::new(), Settled::Declined { over: names });
    }
    let stood_in = super::curating::passed_over(
        manifest,
        (installed, trusted),
        capability,
        chosen.filler(capability),
        &names,
    );
    let held: Vec<Claimant> = held
        .iter()
        .filter(|one| !stood_in.contains(&one.service))
        .cloned()
        .collect();
    let names: Vec<String> = held.iter().map(|one| one.service.clone()).collect();
    if wiring.each && !names.is_empty() {
        if stood_in.is_empty() {
            return (names, Settled::Each);
        }
        return (
            names,
            Settled::Chosen {
                whose: Whose::Operator,
                why: chosen.why(capability).map(str::to_owned),
                over: stood_in,
            },
        );
    }

    let picked = settled_on(
        (installed, trusted),
        &names,
        chosen.filler(capability),
        wiring.filled_by.as_deref(),
    )
    .filter(|_| names.len() > 1 || !stood_in.is_empty())
    .map(|(service, whose)| {
        let why = match whose {
            Whose::Operator => chosen.why(capability).map(str::to_owned),
            Whose::Stack => wiring.why.clone(),
        };
        (service, whose, why)
    });

    match picked {
        Some((service, whose, why)) => (
            vec![service.clone()],
            Settled::Chosen {
                whose,
                why,
                over: names
                    .iter()
                    .filter(|one| **one != service)
                    .chain(&stood_in)
                    .cloned()
                    .collect(),
            },
        ),
        // Nobody chose, so the claimants answer for themselves — through the one
        // function that decides what a set of claims comes to, rather than through a
        // second opinion about it kept here.
        None => match fills(&held) {
            Filling::By { service } => (vec![service], Settled::Outright),
            Filling::Contested { claimants } => (Vec::new(), Settled::Contested { claimants }),
            Filling::Unfilled => (Vec::new(), Settled::Unfilled),
        },
    }
}

/// Every link the stack declares, then the core's own ask of each capability only it asks
/// that something here claims, then every ask each installed plugin's services make,
/// answered against everything installed that claims what it asks.
///
/// An ask the stack declares for a service a first-party part has moved in place of is
/// left out: the part's own service asks for itself, by its plugin's asks, and each of
/// those is settled by the stack's choice for that capability as every plugin's ask is.
///
/// The service that takes invitations back is linked to the media server that holds the
/// household's accounts, whichever the stack names.
///
/// A choice the stack made for what lemonfiber itself asks is no link of its own: it settles
/// the core's ask.
///
/// A link naming a `why` it should not have, or asking for something of the wrong
/// shape, is the validator's business rather than this one's: what is read here is a
/// manifest that has already been checked, and a reader that second-guessed it would
/// be a second opinion on the same file.
#[must_use]
pub fn settle(manifest: &Manifest, installed: &[Installed], chosen: &Chosen) -> Vec<Wired> {
    settle_trusting(
        manifest,
        installed,
        chosen,
        crate::plugin::first_party::TRUSTED,
    )
}

/// As [`settle`], with `trusted` as the plugins that are first-party.
#[must_use]
pub fn settle_trusting(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
    trusted: &[FirstParty],
) -> Vec<Wired> {
    let acts_on = super::declining::acts_on(manifest, (installed, trusted), chosen);
    let named = manifest
        .wirings
        .iter()
        .filter(|wiring| !acts_on.stands_for(wiring));
    let stack = named.filter_map(|wiring| {
        let reaches = match (wiring.asks.as_deref(), wiring.to.as_deref()) {
            (Some(_), None) if wiring.by == lemonfiber_manifest::ITSELF => return None,
            (Some(_), None) if crate::project::moving(installed, &wiring.by, trusted).is_some() => {
                return None;
            }
            (Some(capability), None) => reached(
                manifest,
                (installed, trusted),
                wiring,
                &stack_ask(capability),
                chosen,
            ),
            (None, Some(service)) => Reaches::ByName {
                service: service.to_owned(),
                why: wiring.why.clone().unwrap_or_default(),
            },
            _ => return None,
        };
        Some(Wired {
            by: wiring.by.clone(),
            origin: Origin::Bundled,
            reaches,
        })
    });
    let implied =
        crate::project::written_trusting(manifest, installed, trusted).flat_map(|service| {
            crate::plugin::implied(&service.env, service.network.as_ref())
                .into_iter()
                .filter(|ask| {
                    !manifest.wirings.iter().any(|wiring| {
                        wiring.by == service.id
                            && wiring.asks.as_deref() == Some(ask.capability.as_str())
                            && ask.files.is_none()
                    })
                })
                .map(|ask| Wired {
                    by: service.id.clone(),
                    origin: Origin::Bundled,
                    reaches: reached(
                        manifest,
                        (installed, trusted),
                        &plugins_ask(manifest, &service.id, &ask),
                        &ask,
                        chosen,
                    ),
                })
        });
    let core = ASKED_BY_THE_CORE
        .into_iter()
        .filter(|capability| !claimants(manifest, installed, (capability, &[]), trusted).is_empty())
        .map(|capability| {
            let ask = stack_ask(capability);
            Wired {
                by: crate::PRODUCT.to_owned(),
                origin: Origin::Bundled,
                reaches: reached(
                    manifest,
                    (installed, trusted),
                    &plugins_ask(manifest, crate::PRODUCT, &ask),
                    &ask,
                    chosen,
                ),
            }
        });
    let brought = installed.iter().flat_map(|one| {
        one.services.iter().flat_map(move |placed| {
            placed
                .asking()
                .into_iter()
                .filter(move |ask| {
                    !awaited_and_unclaimed(manifest, installed, trusted, &ask.capability)
                })
                .map(move |ask| {
                    let wiring = plugins_ask(manifest, &placed.service, &ask);
                    Wired {
                        by: placed.service.clone(),
                        origin: Origin::Plugin {
                            named: one.plugin.clone(),
                        },
                        reaches: reached(manifest, (installed, trusted), &wiring, &ask, chosen),
                    }
                })
        })
    });
    let mut wired: Vec<Wired> = stack.chain(implied).chain(core).chain(brought).collect();
    wired.extend(acts_on.linked());
    wired
}

/// Whether `capability` awaits its bundled declarer and nothing here claims it: an ask
/// for one is wired to nothing and said nowhere until something installed fills it.
fn awaited_and_unclaimed(
    manifest: &Manifest,
    installed: &[Installed],
    trusted: &[FirstParty],
    capability: &str,
) -> bool {
    lemonfiber_plugin::claiming::awaiting(capability)
        && claimants(manifest, installed, (capability, &[]), trusted).is_empty()
}

/// Whether `wired` is the core's own ask of a capability it is filled for, which the core
/// reaches over its contract as it reaches every filler of one, so no
/// network is derived for it.
#[must_use]
pub(crate) fn asked_by_the_core(wired: &Wired) -> bool {
    wired.by == crate::PRODUCT
        && wired.origin == Origin::Bundled
        && matches!(&wired.reaches, Reaches::Asked { capability, .. }
            if ASKED_BY_THE_CORE.contains(&capability.as_str()))
}

/// A link of the stack's asking for `capability`, narrowed by nothing, of every filler at
/// once where the core asks that of each.
pub(super) fn stack_ask(capability: &str) -> Asking {
    Asking {
        capability: capability.to_owned(),
        each: ASKED_OF_EACH_BY_THE_CORE.contains(&capability),
        native: None,
        files: None,
        media_types: Vec::new(),
    }
}

/// What `ask` reaches, against everything installed that claims its capability and files
/// the medium it narrows to, talking in the upstream's own API where it names one.
pub(super) fn reached(
    manifest: &Manifest,
    (installed, trusted): (&[Installed], &[FirstParty]),
    wiring: &Wiring,
    ask: &Asking,
    chosen: &Chosen,
) -> Reaches {
    let held = held_for(manifest, (installed, trusted), ask);
    let (services, settled) =
        answering(manifest, (installed, trusted), (wiring, &held), ask, chosen);
    Reaches::Asked {
        capability: ask.capability.clone(),
        services,
        settled,
        origins: origins(&held),
        native: ask.native.clone(),
        files: ask.files.clone(),
        media_types: ask.media_types.clone(),
    }
}

/// Everything installed that claims what `ask` asks and files the medium it narrows to.
pub(super) fn held_for(
    manifest: &Manifest,
    (installed, trusted): (&[Installed], &[FirstParty]),
    ask: &Asking,
) -> Vec<Claimant> {
    let narrowed_to = ask.narrowed_to();
    claimants(
        manifest,
        installed,
        (&ask.capability, &narrowed_to),
        trusted,
    )
}

/// Which services of `held` answer `ask` as `wiring` makes it, and how that is settled.
pub(super) fn answering(
    manifest: &Manifest,
    (installed, trusted): (&[Installed], &[FirstParty]),
    (wiring, held): (&Wiring, &[Claimant]),
    ask: &Asking,
    chosen: &Chosen,
) -> (Vec<String>, Settled) {
    let (services, settled) = asked(
        (manifest, wiring),
        &ask.capability,
        held,
        chosen,
        (installed, trusted),
    );
    match ask.native.as_ref() {
        Some(apis) => in_native(installed, &services, settled, apis),
        None => (services, settled),
    }
}

/// What an ask in any of the APIs `apis` settles on: the upstream each adapter in
/// `services` fronts, where that upstream declares one of them, each other service as
/// itself, where it declares one of them or no API of its own, and unfilled where none is
/// left.
fn in_native(
    installed: &[Installed],
    services: &[String],
    settled: Settled,
    apis: &lemonfiber_manifest::container::Apis,
) -> (Vec<String>, Settled) {
    let spoken: Vec<String> = services
        .iter()
        .filter_map(|service| spoken_by(installed, service, apis))
        .collect();
    if spoken.is_empty() && !services.is_empty() {
        (spoken, Settled::Unfilled)
    } else {
        (spoken, settled)
    }
}

/// What of `service` an ask in any of the APIs `apis` reaches: the upstream it fronts
/// where it is an adapter and that upstream declares one of them, and `service` itself
/// where it fronts nothing and declares one of them or no API of its own.
fn spoken_by(
    installed: &[Installed],
    service: &str,
    apis: &lemonfiber_manifest::container::Apis,
) -> Option<String> {
    let speaks = |placed: &Placed| {
        placed
            .native
            .as_deref()
            .is_none_or(|own| apis.names_any(own))
    };
    let Some((one, placed)) = installed.iter().find_map(|one| {
        one.services
            .iter()
            .find(|placed| placed.service == service)
            .map(|placed| (one, placed))
    }) else {
        return Some(service.to_owned());
    };
    match placed.fronts.as_deref() {
        Some(upstream) => one
            .services
            .iter()
            .find(|placed| {
                placed.service == upstream
                    && placed
                        .native
                        .as_deref()
                        .is_some_and(|own| apis.names_any(own))
            })
            .map(|placed| placed.service.clone()),
        None => speaks(placed).then(|| service.to_owned()),
    }
}

/// A plugin's ask as a link of the stack's, carrying the stack's own choice for that
/// capability.
pub(super) fn plugins_ask(manifest: &Manifest, by: &str, ask: &Asking) -> Wiring {
    let stacks = stacks(manifest, &ask.capability);
    Wiring {
        by: by.to_owned(),
        asks: Some(ask.capability.clone()),
        each: ask.each,
        filled_by: stacks.and_then(|wiring| wiring.filled_by.clone()),
        to: None,
        why: stacks.and_then(|wiring| wiring.why.clone()),
    }
}

/// Every ask nothing fills, each naming what asked for it.
#[must_use]
pub fn unfilled(wired: &[Wired]) -> Vec<Unfilled> {
    wired
        .iter()
        .filter_map(|one| match &one.reaches {
            Reaches::Asked {
                capability,
                settled: Settled::Unfilled,
                native,
                files,
                media_types,
                ..
            } => Some(Unfilled {
                by: one.by.clone(),
                capability: capability.clone(),
                native: native.clone(),
                files: files.clone(),
                media_types: media_types.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// Every service filling each capability the stack asks for, for any link asking it.
///
/// Links asking one capability can settle on different services, an ask narrowed to the
/// media it files reaching only their fillers, so each capability holds every service
/// any of its links reaches, in the order the links reach them: an ask in the
/// upstream's own API reaches the upstream, and is filled by the claimant of
/// `installed` fronting it. Only what is settled appears: a contest and an unfilled ask
/// are both *nobody*, and a caller handed a name for either would be wiring to a guess.
#[must_use]
pub fn filled(wired: &[Wired], installed: &[Installed]) -> BTreeMap<String, Vec<String>> {
    let mut held: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for one in wired {
        if let Reaches::Asked {
            capability,
            services,
            origins,
            ..
        } = &one.reaches
        {
            for service in services {
                let filler = fronting(installed, origins, service);
                let fillers = held.entry(capability.clone()).or_default();
                if !fillers.contains(&filler) {
                    fillers.push(filler);
                }
            }
        }
    }
    held
}

/// The claimant among `origins` fronting `service`, where an ask in its own API reached
/// it, and `service` itself otherwise.
fn fronting(installed: &[Installed], origins: &BTreeMap<String, Origin>, service: &str) -> String {
    installed
        .iter()
        .flat_map(|one| &one.services)
        .find(|placed| {
            placed.fronts.as_deref() == Some(service) && origins.contains_key(&placed.service)
        })
        .map_or_else(|| service.to_owned(), |placed| placed.service.clone())
}
