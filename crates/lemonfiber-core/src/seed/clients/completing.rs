//! Handing a curator the folder each download client's completed downloads land in, where
//! it is handed one.
//!
//! A client registered with the folder holds it from the start. One the curator held
//! before it took the folder, or one holding the folder lemonfiber handed it last while
//! its category's folder is now another, is handed it in place, with the category the
//! curator holds for it, so an operator's category stays theirs. A folder the operator
//! chose is kept and said as drift.

use super::{client_field, unreached, Baselines, Client, DownloadClient, RegisteredClient};
use super::{State, Wiring};
use crate::baseline::Origin;
use crate::instant::Instant;

/// The baseline field the folder handed to the client at `want`'s endpoint is recorded
/// under.
fn completed_field(want: &DownloadClient) -> String {
    format!("{}:completed", client_field(want))
}

/// How handing the folder to `want`'s client stood.
fn describe(service: &str, want: &DownloadClient) -> String {
    format!("{}'s completed folder into {service}", want.name)
}

/// Hand `want`'s completed folder to the client `have` the curator holds at its endpoint,
/// after the client itself was wired to `wired`: nothing to say where nothing is handed,
/// the client was not reached or the folder is already the one it holds.
pub(super) async fn hand_completed(
    client: &dyn Client,
    service: &str,
    want: &DownloadClient,
    (have, wired): (Option<&RegisteredClient>, &State),
    baselines: &mut Baselines<'_>,
    at: Instant,
) -> Option<Wiring> {
    let folder = want.completed.as_ref()?;
    let field = completed_field(want);
    let written_with_it = matches!(wired, State::Wired) && !baselines.rehearsing;
    let Some(have) = have else {
        if written_with_it {
            baselines.records.record(service, &field, folder, at);
        }
        return None;
    };
    if written_with_it && baselines.reset {
        baselines.records.record(service, &field, folder, at);
        return None;
    }
    let held = have.completed.as_ref();
    if held == Some(folder) {
        if !baselines.rehearsing {
            baselines.records.record(service, &field, folder, at);
        }
        return None;
    }
    let ours_before = baselines
        .expected
        .entry(service, &field)
        .is_some_and(|record| record.origin == Origin::Written && Some(&record.value) == held);
    let theirs = held.is_some() && !ours_before;
    if theirs && baselines.adopt {
        if let Some(value) = held {
            baselines.records.adopt(service, &field, value, at);
        }
        return Some(Wiring::settled(describe(service, want), State::Adopted));
    }
    if theirs && !baselines.reset {
        return Some(Wiring::settled(describe(service, want), State::Drifted));
    }
    if baselines.rehearsing {
        let would = State::WouldWire {
            yours: held.cloned(),
            ours: Some(folder.clone()),
        };
        return Some(Wiring::settled(describe(service, want), would));
    }
    let handed = DownloadClient {
        category: have
            .category
            .clone()
            .unwrap_or_else(|| want.category.clone()),
        ..want.clone()
    };
    let state = match client.update_download_client(&have.id, &handed).await {
        Ok(()) => {
            baselines.records.record(service, &field, folder, at);
            State::Wired
        }
        Err(failure) => unreached(&failure),
    };
    Some(Wiring::settled(describe(service, want), state))
}
