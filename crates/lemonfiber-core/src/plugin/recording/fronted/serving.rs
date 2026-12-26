//! What a recording serves: the upstream's container and the adapter's beside it, or the
//! one container of a service that is its own upstream, and every party its cases point
//! it at.

use std::path::Path;

use lemonfiber_contract::conformance::filed;

use super::super::settled::settled_as;
use super::super::Recorder;
use super::preparing::Prepared;
use super::speaking::contracts;
use super::{enveloping, Faulted, Fronting};
use crate::fence::Pass;
use crate::plugin::installed::Placed;
use crate::plugin::program::{Operator, Throwaway};
use crate::ports::program::Unran;
use crate::ports::serving::{Answering, Bound, Serve, StandIn};

/// The upstream's container reaching `reaching`, and the adapter's beside it where it is
/// apart from its upstream: as lemonfiber runs them, both run as whoever owns their copies
/// as install runs both as the operator, the adapter from the image a check names in place
/// of its pin, its upstream's copy mounted where it shares its upstream's configuration and
/// its rehearsal sibling's where it names one. An adapter that is its own upstream is the
/// one container, run as the adapter. An adapter running inside the upstream it fronts
/// has its ports published by the upstream's container. An upstream that runs only at the
/// times its schedule names is never started: its adapter is the one container, reaching
/// `reaching`, with the upstream's copy mounted where it shares it.
pub(super) fn serves(
    recorder: Recorder<'_>,
    upstream: &Placed,
    adapter: Fronting<'_>,
    prepared: &Prepared<'_>,
    reaching: Vec<String>,
) -> (Serve, Option<Serve>) {
    let operator = operator(prepared);
    let alone = adapter.placed.service == upstream.service;
    let shared = adapter
        .placed
        .fields
        .shares_config
        .as_ref()
        .filter(|at| {
            !alone
                && adapter.placed.fronts.as_deref() == Some(upstream.service.as_str())
                && lemonfiber_manifest::container::is_target(at, adapter.placed.takes_data)
        })
        .map(|at| Bound {
            source: prepared.copy.path().to_path_buf(),
            target: at.clone(),
            read_only: false,
        });
    let rehearsed = shared
        .as_ref()
        .and(adapter.placed.fields.rehearsal.as_ref())
        .zip(prepared.rehearsal.as_ref())
        .filter(|(rehearsal, _)| {
            lemonfiber_manifest::container::is_target(&rehearsal.at, adapter.placed.takes_data)
        })
        .map(|(rehearsal, copy)| Bound {
            source: copy.path().to_path_buf(),
            target: rehearsal.at.clone(),
            read_only: false,
        });
    let adapting = |data: Option<&Path>| {
        let started = settled_as(adapter.placed, prepared.held(), data, &operator);
        let mut binds = started.binds.clone();
        binds.extend(shared.clone());
        binds.extend(rehearsed.clone());
        Serve {
            image: recorder
                .taking
                .adapter()
                .map_or_else(|| started.image.clone(), str::to_owned),
            binds,
            env: started
                .env
                .iter()
                .chain(&prepared.settings.adapter)
                .cloned()
                .collect(),
            ..started
        }
    };
    if upstream.fields.schedule.is_some() && !alone {
        return (
            Serve {
                reaching,
                ..adapting(None)
            },
            None,
        );
    }
    let settled = if alone {
        adapting(prepared.data.as_deref())
    } else {
        settled_as(
            upstream,
            &prepared.copy,
            prepared.data.as_deref(),
            &operator,
        )
    };
    let beside = (!alone).then(|| adapting(None));
    let serve = Serve {
        reaching,
        env: settled
            .env
            .iter()
            .chain(&prepared.settings.upstream)
            .chain(&prepared.env)
            .cloned()
            .collect(),
        holds: beside
            .iter()
            .filter(|adapter| adapter.inside)
            .flat_map(|adapter| adapter.listens.into_iter().chain(adapter.contract))
            .collect(),
        ..settled
    };
    (serve, beside)
}

/// Whoever owns the copy holding the adapter's key, as both containers run.
pub(super) fn operator(prepared: &Prepared<'_>) -> Operator {
    owned_by(prepared.held())
}

/// Whoever owns `held`, as every container of a recording beside its adapter runs.
pub(super) fn owned_by(held: &Throwaway) -> Operator {
    held.owner()
        .map_or_else(Operator::recording, |(uid, gid)| Operator {
            ids: (uid.to_string(), gid.to_string()),
            ..Operator::recording()
        })
}

/// Every party the cases of each contract `adapter` speaks point the upstream at, by the
/// host and port they name it on, each answering on a port of this machine chosen for it
/// until it is dropped.
pub(super) async fn parties(
    recorder: Recorder<'_>,
    adapter: Fronting<'_>,
    upstream: &Placed,
    enveloped: bool,
) -> Result<(Vec<Pass>, Vec<Box<dyn Answering>>), Faulted> {
    let asked: Vec<String> = contracts(adapter.service)
        .iter()
        .flat_map(|(_, capability)| filed(capability, &upstream.media_types))
        .map(|case| case.asks.to_string())
        .collect();
    let mut passes = Vec::new();
    let mut answering = Vec::new();
    for party in lemonfiber_contract::capabilities::parties(&upstream.media_types) {
        if !asked.iter().any(|asks| asks.contains(party.host)) {
            continue;
        }
        let answered = chosen(recorder, &party.answering)
            .await
            .map_err(|unran| Faulted::new(party.named, unran.to_string(), Vec::new()))?;
        passes.push(passed(party.host, &party.answering, answered.as_ref()));
        answering.push(answered);
    }
    for (host, stand_in) in enveloped.then(enveloping::parties).into_iter().flatten() {
        let answered = chosen(recorder, &stand_in)
            .await
            .map_err(|unran| Faulted::new(host, unran.to_string(), Vec::new()))?;
        passes.push(passed(host, &stand_in, answered.as_ref()));
        answering.push(answered);
    }
    Ok((passes, answering))
}

/// `stand_in` answering on a port of this machine chosen for it.
async fn chosen(recorder: Recorder<'_>, stand_in: &StandIn) -> Result<Box<dyn Answering>, Unran> {
    recorder
        .serving
        .stand_in(&StandIn {
            port: 0,
            ..stand_in.clone()
        })
        .await
}

/// `stand_in`, asked as `host` on its own port and `answered` on the port chosen for it,
/// as a fence carries a connection through to it.
fn passed(host: &str, stand_in: &StandIn, answered: &dyn Answering) -> Pass {
    Pass {
        host: host.to_owned(),
        port: stand_in.port,
        answered: Some(answered.port()),
    }
}
