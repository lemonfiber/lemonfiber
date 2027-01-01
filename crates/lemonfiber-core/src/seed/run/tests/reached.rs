//! Every address the core hands a service to pass requests on to, held against the
//! networks the project places that service on.

use std::net::Ipv4Addr;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::request::gate;
use lemonfiber_contract::capabilities::stream::guard;
use lemonfiber_manifest::Manifest;

use super::super::enveloping::enveloped;
use super::super::fulfilling;
use crate::plugin::Installed;
use crate::ports::service::Guarded;
use crate::test_support::{MEDIA_ADAPTER, MEDIA_UPSTREAM, a_contracted_media_server, adapted};
use crate::topology::{Placed, Topology};
use crate::wiring::{Chosen, Filler, Fillers};

/// A stack, as what the core asks of its services and as the networks it places them on.
struct Stack {
    fillers: Fillers,
    topology: Topology,
}

impl Stack {
    /// The embedded stack with `installed` moved in, the pass service running beside it,
    /// and none of its services that `leaving` answers true for.
    fn of(installed: &[Installed], leaving: fn(&[String]) -> bool) -> Self {
        let Ok(mut manifest) = Manifest::from_toml(lemonfiber_bundled::STACK) else {
            unreachable!("the embedded stack parses");
        };
        manifest
            .services
            .retain(|service| !leaving(&service.provides));
        let chosen = Chosen::default();
        Self {
            fillers: Fillers::of(&manifest, installed, &chosen, None),
            topology: crate::project::topology(&manifest, installed, &chosen, true, &|_| None),
        }
    }

    /// The one service that fills `capability`.
    fn filling(&self, capability: &str) -> &Filler {
        let Some((filler, _)) = self.fillers.filling(capability) else {
            unreachable!("nothing fills {capability}");
        };
        filler
    }

    /// Whether `by` is on a network the service named `host` is on.
    fn reaches(&self, by: &Filler, host: &str) -> bool {
        let runs_on = self.topology.namespace(&by.id).unwrap_or(&by.id);
        self.topology.beside(runs_on).contains(host)
    }

    /// The service holding `address` on a network `by` is on.
    fn holder(&self, by: &Filler, address: Ipv4Addr) -> Option<&str> {
        let runs_on = self.topology.namespace(&by.id).unwrap_or(&by.id);
        let own = self.topology.placed.get(runs_on).and_then(Placed::on)?;
        self.topology
            .placed
            .iter()
            .find(|(_, placed)| {
                placed.on().is_some_and(|on| {
                    on.iter()
                        .any(|(name, held)| own.contains_key(name) && *held == Some(address))
                })
            })
            .map(|(id, _)| id.as_str())
    }

    /// The envelope the guard is handed.
    fn envelope(&self) -> Guarded {
        enveloped(
            &self.fillers,
            self.filling(serve::CAPABILITY),
            lemonfiber_fixtures::declaring::enforceable(),
        )
    }
}

/// The name or address `url` names a service by.
fn host(url: &str) -> &str {
    let (_, rest) = url.split_once("://").unwrap_or(("", url));
    rest.split([':', '/']).next().unwrap_or(rest)
}

/// Whether what a service provides holds `media.serve`.
fn serves_media(provides: &[String]) -> bool {
    provides.iter().any(|one| one == serve::CAPABILITY)
}

/// The embedded stack with every part the bundle installs moved in.
fn shipped() -> Stack {
    Stack::of(&adapted::installed_parts(), |_| false)
}

/// The same with a plugin's media server, an adapter in front of its upstream, in the
/// place of every one the stack ships.
fn served_by_another() -> Stack {
    let mut installed: Vec<Installed> = adapted::installed_parts()
        .into_iter()
        .filter(|part| !part.services.iter().any(|one| serves_media(&one.provides)))
        .collect();
    installed.push(a_contracted_media_server(None));
    Stack::of(&installed, serves_media)
}

#[test]
fn everything_the_guards_envelope_names_is_on_a_network_the_guard_is_on() {
    for (stack, (upstream, adapter)) in [
        (shipped(), ("jellyfin", "jellyfin-adapter")),
        (served_by_another(), (MEDIA_UPSTREAM, MEDIA_ADAPTER)),
    ] {
        let guarding = stack.filling(guard::CAPABILITY);
        let envelope = stack.envelope();
        let through = envelope.adapter.as_deref().map(host);

        assert_eq!(
            (host(&envelope.upstream), through),
            (upstream, Some(adapter))
        );
        for named in [upstream, adapter] {
            assert!(
                stack.reaches(guarding, named),
                "{} is told to reach {named} and shares no network with it: {:?}",
                guarding.id,
                stack.topology.placed
            );
        }

        let held_by = |named: &str| {
            named
                .parse::<Ipv4Addr>()
                .ok()
                .and_then(|address| stack.holder(guarding, address))
        };
        assert_eq!(
            held_by(&envelope.proxy),
            stack.fillers.proxy().map(|proxy| proxy.id.as_str())
        );
        assert_eq!(held_by(host(&envelope.pass)), Some(crate::pass::SERVICE));
    }
}

#[test]
fn everything_the_request_gate_is_routed_to_is_on_a_network_the_gate_is_on() {
    let stack = shipped();
    let gating = stack.filling(gate::CAPABILITY);
    let signing_in = stack.filling(source::CAPABILITY);
    let server = stack.fillers.fronted_by(signing_in).unwrap_or(signing_in);
    let mut routed: Vec<String> = fulfilling(&stack.fillers)
        .into_iter()
        .map(|fulfils| fulfils.at.host.clone())
        .collect();
    assert!(!routed.is_empty(), "the gate is routed to no curator");
    routed.push(server.id.clone());

    for named in routed {
        assert!(
            stack.reaches(gating, &named),
            "{} is routed to {named} and shares no network with it: {:?}",
            gating.id,
            stack.topology.placed
        );
    }
}
