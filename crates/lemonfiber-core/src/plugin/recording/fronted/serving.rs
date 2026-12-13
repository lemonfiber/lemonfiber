//! What a recording serves: the upstream's container and the adapter's beside it, or the
//! one container of a service that is its own upstream, and every party its cases point
//! it at.

use std::path::Path;

use lemonfiber_contract::conformance::filed;

use super::super::served::settled_as;
use super::super::Recorder;
use super::preparing::Prepared;
use super::speaking::contracts;
use super::{enveloping, Faulted, Fronting};
use crate::plugin::installed::Placed;
use crate::plugin::program::Operator;
use crate::ports::serving::{Bound, Serve};

/// The upstream's container reaching `reaching`, and the adapter's beside it where it is
/// apart from its upstream: as lemonfiber runs them, both run as whoever owns their copies
/// as install runs both as the operator, the adapter from the
/// image a check names in place of its pin, its upstream's copy mounted where it shares
/// its upstream's configuration and its rehearsal sibling's where it names one. An adapter that is its own upstream is the
/// one container, run as the adapter. An upstream that runs only at the times its
/// schedule names is never started: its adapter is the one container, reaching
/// `reaching`, with the upstream's copy mounted where it shares it.
pub(super) fn serves(
    recorder: Recorder<'_>,
    upstream: &Placed,
    adapter: Fronting<'_>,
    prepared: &Prepared,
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
    let serve = Serve {
        reaching,
        env: settled.env.iter().chain(&prepared.env).cloned().collect(),
        ..settled
    };
    (serve, (!alone).then(|| adapting(None)))
}

/// Whoever owns the copy holding the adapter's key, as both containers run.
fn operator(prepared: &Prepared) -> Operator {
    prepared
        .held()
        .owner()
        .map_or_else(Operator::recording, |(uid, gid)| Operator {
            ids: (uid.to_string(), gid.to_string()),
            ..Operator::recording()
        })
}

/// The adapter's rehearsal sibling, where it names one apart from its upstream: run as the
/// upstream runs, from its own pin, with its own copy and the upstream's library, reaching
/// whatever the upstream reaches.
pub(super) fn rehearsing(
    adapter: Fronting<'_>,
    prepared: &Prepared,
    reaching: &[String],
) -> Option<Serve> {
    let (_, sibling) = adapter.rehearsal?;
    let copy = prepared.rehearsal.as_ref()?;
    Some(Serve {
        reaching: reaching.to_vec(),
        ..settled_as(sibling, copy, prepared.data.as_deref(), &operator(prepared))
    })
}

/// Every party the cases of each contract `adapter` speaks point the upstream at, by the
/// host they name it on, each answering until it is dropped.
pub(super) async fn parties(
    recorder: Recorder<'_>,
    adapter: Fronting<'_>,
    upstream: &Placed,
    enveloped: bool,
) -> Result<(Vec<String>, Vec<Box<dyn crate::ports::serving::Answering>>), Faulted> {
    let asked: Vec<String> = contracts(adapter.service)
        .iter()
        .flat_map(|(_, capability)| filed(capability, &upstream.media_types))
        .map(|case| case.asks.to_string())
        .collect();
    let mut reaching = Vec::new();
    let mut answering = Vec::new();
    for party in lemonfiber_contract::capabilities::parties(&upstream.media_types) {
        if !asked.iter().any(|asks| asks.contains(party.host)) {
            continue;
        }
        let answered = recorder
            .serving
            .stand_in(&party.answering)
            .await
            .map_err(|unran| Faulted::new(party.named, unran.to_string(), Vec::new()))?;
        reaching.push(party.host.to_owned());
        answering.push(answered);
    }
    for (host, stand_in) in enveloped.then(enveloping::parties).into_iter().flatten() {
        let answered = recorder
            .serving
            .stand_in(&stand_in)
            .await
            .map_err(|unran| Faulted::new(host, unran.to_string(), Vec::new()))?;
        reaching.push(host.to_owned());
        answering.push(answered);
    }
    Ok((reaching, answering))
}
