//! Putting a service's connections back to lemonfiber's own.
//!
//! The opposite of adopting: it discards an operator's edits, so it names every one of
//! them before it is confirmed and reverts nothing it did not show.

use super::{
    curators, load_baseline, project_directory, reading, save_baseline, wanted_clients, Ctx,
};

use crate::instant::Instant;
use crate::ports::service::DownloadClient;

/// What putting connections back came to: each connection, each service a stop left running,
/// and each part stopped, or that a yes would stop.
pub(crate) type PutBack = (
    Vec<crate::seed::Wiring>,
    Vec<crate::model::Unstopped>,
    Vec<crate::model::ResetStop>,
);

/// Revert every drifted service connection to lemonfiber's own — or, unconfirmed, report
/// which would be. The connection side of a full reset: for each curator, a download-client
/// category the operator changed is written back through the update op (on confirm) or
/// only listed (on preview). Read-only until confirmed, so a preview changes nothing. Beside
/// them, each service a stop of a part the reset could not claim left running, and each part
/// it stops. A curator that cannot be asked is reported with each connection it was wanted for,
/// and where the record of what lemonfiber last wrote cannot be read, every connection is, with
/// the record itself, which is left as it is.
pub(crate) async fn reset_connections(ctx: &Ctx, confirm: bool) -> PutBack {
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return PutBack::default();
    };
    // A register that is there and will not read is a machine that cannot say what fills
    // its asks, and a reset that went on would put back connections to a guess.
    let Ok(register) = crate::app::plugins::read(ctx) else {
        return PutBack::default();
    };
    let project = project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let (fillers, held) = reading(ctx, &manifest, register.installed(), project.as_deref()).await;
    let curating = curators(&fillers);
    let (baseline, lost) = load_baseline(ctx).starting();
    let mut records = baseline.clone();
    let at = ctx.stamp();

    let mut wirings = Vec::new();
    if lost {
        wirings.push(untold(RECORD.to_owned()));
    }
    for curator in curating {
        let wanted = wanted_clients(curator, &fillers, &held);
        if wanted.is_empty() {
            continue;
        }
        if lost {
            let named = |want: &DownloadClient| format!("{} into {}", want.name, curator.name());
            wirings.extend(wanted.iter().map(named).map(untold));
            continue;
        }
        let Some(client) = curator.client(ctx).await else {
            wirings.extend(super::curating::not_yet(curator, &[], &wanted));
            continue;
        };
        wirings.extend(
            reset_curator_connections(
                &client,
                curator.name(),
                &wanted,
                confirm,
                &baseline,
                &mut records,
                at,
            )
            .await,
        );
    }
    let (claimed, unstopped, stops) = super::owning::put_back(
        ctx,
        (&fillers, register.installed()),
        (&baseline, &mut records, at),
        confirm,
    )
    .await;
    wirings.extend(claimed);
    if confirm && !lost {
        save_baseline(ctx, &records);
    }
    (
        crate::app::engine::first::withheld::wirings(ctx, wirings),
        unstopped,
        stops,
    )
}

/// What the record of what lemonfiber last wrote is called where a reset cannot read it.
const RECORD: &str = "the record of what lemonfiber last wrote";

/// `connection` as it stands where nothing tells an edit of it from lemonfiber's own value.
fn untold(connection: String) -> crate::seed::Wiring {
    crate::seed::Wiring::settled(
        connection,
        crate::seed::State::Failed {
            detail: "the record of what lemonfiber last wrote is there and could not be read, so \
                     nothing tells an edit from lemonfiber's own value; `lemonfiber adopt` takes \
                     what stands as the record"
                .to_owned(),
        },
    )
}

/// One curator's side of a connection reset: on confirm, revert each drifted
/// download-client category in place and report each revert, landed or not; on a
/// preview, read the clients and report which categories would be reverted, writing
/// nothing. A service whose clients cannot be read is reported with each it was asked for.
pub(super) async fn reset_curator_connections(
    client: &dyn crate::ports::service::Client,
    curator: &str,
    wanted: &[crate::ports::service::DownloadClient],
    confirm: bool,
    baseline: &crate::baseline::Baseline,
    records: &mut crate::baseline::Baseline,
    at: Instant,
) -> Vec<crate::seed::Wiring> {
    if confirm {
        let mut journal = crate::journal::Journal::new();
        let reverted = crate::seed::wire_download_clients(
            client,
            curator,
            wanted,
            &mut journal,
            &mut crate::seed::Baselines {
                expected: baseline,
                records,
                adopt: false,
                reset: true,
                // A reset is never a rehearsal: an unconfirmed one previews through
                // `preview_reverts` above and never reaches the writing pass at all.
                rehearsing: false,
            },
            at,
        )
        .await;
        reverted
            .into_iter()
            .filter(|wiring| {
                matches!(wiring.state, crate::seed::State::Wired)
                    || crate::app::reset::standing(&wiring.state).is_some()
            })
            .collect()
    } else {
        match client.download_clients().await {
            Ok(existing) => preview_reverts(&existing, wanted, curator, baseline),
            Err(failure) => wanted
                .iter()
                .map(|want| {
                    crate::seed::Wiring::settled(
                        format!("{} into {curator}", want.name),
                        crate::seed::unreached(&failure),
                    )
                })
                .collect(),
        }
    }
}

/// The connections a reset would revert, read only: each wanted client the service
/// holds whose category drifted from lemonfiber's. The same three-way comparison the
/// reverting pass makes, through the one shared observer, so a preview and a confirm
/// judge drift identically rather than by two hand-inlined comparisons.
pub(super) fn preview_reverts(
    existing: &[crate::ports::service::RegisteredClient],
    wanted: &[crate::ports::service::DownloadClient],
    curator: &str,
    baseline: &crate::baseline::Baseline,
) -> Vec<crate::seed::Wiring> {
    let mut wirings = Vec::new();
    for want in wanted {
        let Some(have) = existing
            .iter()
            .find(|have| have.host == want.host && have.port == want.port)
        else {
            continue;
        };
        let observed = crate::seed::observe_client(
            Some(have),
            want,
            baseline.entry(curator, &crate::seed::client_field(want)),
        );
        if matches!(
            observed,
            crate::seed::Observed::Drifted
                | crate::seed::Observed::Stale
                | crate::seed::Observed::Conflicted
                | crate::seed::Observed::Adopted
        ) {
            wirings.push(crate::seed::Wiring::settled(
                format!("{} into {curator}", want.name),
                crate::seed::State::Drifted,
            ));
        }
    }
    wirings
}
