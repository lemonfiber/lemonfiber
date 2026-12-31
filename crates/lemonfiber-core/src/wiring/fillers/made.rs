//! Each service on this machine as a filler: the stack's own, and each installed plugin's.

use std::collections::BTreeMap;
use std::path::Path;

use lemonfiber_contract::adapter::{UPSTREAM_PASSWORD, UPSTREAM_USERNAME};
use lemonfiber_manifest::Service;

use super::{Address, Filler};
use crate::origin::Origin;
use crate::plugin::{Accounts, Installed, Placed, Reached};

/// The `upstream.json` fields an adapter hands its upstream an account in.
const ACCOUNT: [&str; 2] = [UPSTREAM_USERNAME, UPSTREAM_PASSWORD];

/// One of the stack's own services, as something reaching it needs it.
pub(super) fn bundled(service: &Service, services: &[Service], project: Option<&Path>) -> Filler {
    Filler {
        id: service.id.clone(),
        name: service.name.clone(),
        origin: Origin::Bundled,
        address: service.listens.or(service.port).map(|port| Address {
            host: host(service, services),
            port,
        }),
        published: service.port,
        contract: None,
        confined_to: project
            .map(|project| crate::app::targets::service_config_dir(project, &service.id)),
        config_at: None,
        media_types: service.media_types.clone(),
        provides: service.provides.clone(),
        contracts: Vec::new(),
        first_party: false,
        granted: Vec::new(),
        minted: None,
        account: Vec::new(),
        majors: service.majors(),
        fronts: None,
        inside: None,
        rehearsal: None,
        upstream: BTreeMap::new(),
        accounts: None,
        accounts_at: None,
        native: None,
        replaces: None,
        own: service.own.clone(),
        operated: None,
        via: service
            .network
            .as_ref()
            .and_then(|network| network.via.clone()),
        fenced: service.fenced(),
        installed_at: None,
    }
}

/// The port `placed` answers on inside the project's networks: the one it says it listens on,
/// and the one it is published on where it says none.
fn answering(placed: &Placed) -> Option<u16> {
    placed
        .listens
        .or_else(|| placed.reached.as_ref().map(Reached::port))
}

/// One installed plugin's service, as something reaching it needs it.
///
/// Reached at its own id until [`Fillers::trusting`] places one taking `network.via` at
/// the service whose network it runs inside.
pub(super) fn brought(
    one: &Installed,
    placed: &Placed,
    project: Option<&Path>,
    trusted: &[crate::plugin::first_party::FirstParty],
) -> Filler {
    let plugin = one.plugin.as_str();
    Filler {
        id: placed.service.clone(),
        name: placed.called().to_owned(),
        origin: Origin::Plugin {
            named: plugin.to_owned(),
        },
        address: answering(placed).map(|port| Address {
            host: placed.service.clone(),
            port,
        }),
        published: placed.published(),
        contract: placed.contract_port(),
        confined_to: project
            .and_then(|project| crate::app::targets::plugin_config_dir(project, placed)),
        config_at: Some(crate::project::entry::configuration(&placed.config_path).to_owned()),
        media_types: placed.media_types.clone(),
        provides: placed.provides.clone(),
        contracts: placed.speaks.clone(),
        first_party: crate::plugin::first_party::holds(trusted, one),
        granted: one
            .granted
            .iter()
            .map(|grant| (grant.credential.clone(), grant.owner.clone()))
            .collect(),
        minted: one
            .declared
            .secrets
            .iter()
            .find(|secret| secret.minted && secret.of == placed.service)
            .map(|secret| crate::settings::named(plugin, &secret.id)),
        account: account(one, placed),
        majors: lemonfiber_manifest::majors(&placed.tag),
        fronts: placed.fronts.clone(),
        inside: placed.inside().map(str::to_owned),
        rehearsal: placed
            .fields
            .rehearsal
            .as_ref()
            .map(|rehearsal| rehearsal.service.clone()),
        upstream: placed.upstream_held(plugin),
        accounts: project.and_then(|project| Accounts::of(one, placed, project)),
        accounts_at: placed.fields.accounts_at.clone(),
        native: placed.native.clone(),
        replaces: placed
            .replaces
            .clone()
            .filter(|service| crate::plugin::first_party::stands_for(trusted, one, service)),
        own: placed.fields.own.clone(),
        operated: None,
        via: placed
            .fields
            .network
            .as_ref()
            .and_then(|network| network.via.clone()),
        fenced: placed
            .fields
            .network
            .as_ref()
            .is_some_and(|network| network.fenced),
        installed_at: one.installed_at,
    }
}

/// The settings of the account each adapter of `one` fronting `placed` signs in to it as.
fn account(one: &Installed, placed: &Placed) -> Vec<String> {
    one.services
        .iter()
        .filter(|adapter| adapter.fronts.as_deref() == Some(placed.service.as_str()))
        .flat_map(|adapter| {
            ACCOUNT
                .iter()
                .filter_map(|field| adapter.upstream.get(*field))
        })
        .map(|secret| crate::settings::named(&one.plugin, secret))
        .collect()
}

/// The name the stack's network resolves a bundled service to: its own id, or the id of
/// the service whose network it runs inside.
fn host(service: &Service, services: &[Service]) -> String {
    service
        .inside(services)
        .map_or_else(|| service.id.clone(), |host| host.id.clone())
}
