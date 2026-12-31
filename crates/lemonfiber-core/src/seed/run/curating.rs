//! Seeding one curator.
//!
//! Everything a single curator needs pointed at it, and the order it has to happen in.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::library::curate;

use super::clients::Held;
use super::connecting::{pairings, Connection};
use super::{
    category_for, escalate_broken_roots, skipped, wanted_roots, Ctx, Path, DATA_ROOT,
    SCHEMA_VERSION_FIELD,
};
use crate::app::needing::{updated, COMPLETED};
use crate::app::targets::{spoken, Spoken};
use crate::ports::service::{Client as _, DownloadClient, RootFolder};
use crate::wiring::{Filler, Fillers};

/// A service that files media, as the core asks it: the service itself, and the service
/// asked for it, which is the adapter of its plugin in front of it where one fronts it.
#[derive(Clone, Copy)]
pub(crate) struct Curator<'a> {
    /// The service that files media.
    named: &'a Filler,
    /// The service asked for it.
    answering: &'a Filler,
}

impl<'a> Curator<'a> {
    /// Its id.
    pub(crate) const fn id(self) -> &'a str {
        self.named.id.as_str()
    }

    /// Its name.
    pub(crate) const fn name(self) -> &'a str {
        self.named.name.as_str()
    }

    /// The media it files.
    pub(crate) const fn media_types(self) -> &'a [String] {
        self.named.media_types.as_slice()
    }

    /// The kind it files, where it files one.
    pub(crate) fn kind(self) -> Option<crate::ports::media::TitleKind> {
        crate::ports::media::TitleKind::of_declared(self.media_types())
    }

    /// Whether it is handed the folder its downloads complete into: where the service asked
    /// for it declares `library.curate` at the minor that carries one.
    pub(crate) fn takes_completed(self) -> bool {
        COMPLETED.met_by(self.answering)
    }

    /// The curator over `library.curate`, through the service asked for it: nothing where
    /// it cannot be asked over it.
    pub(crate) async fn client(self, ctx: &Ctx) -> Option<curate::Adapter> {
        over(ctx, self.answering).await
    }
}

/// The curator `named` over `library.curate`, through the adapter of its plugin in front
/// of it where one fronts it: nothing where it cannot be asked over it.
pub(super) async fn curated(
    ctx: &Ctx,
    fillers: &Fillers,
    named: &Filler,
) -> Option<curate::Adapter> {
    over(ctx, fillers.fronting(named).unwrap_or(named)).await
}

/// `answering` over `library.curate`: nothing where it does not speak the contract or
/// cannot be asked over it.
async fn over(ctx: &Ctx, answering: &Filler) -> Option<curate::Adapter> {
    match spoken(ctx, answering, curate::CAPABILITY, curate::MAJOR).await {
        Spoken::Over(adapter) => Some(curate::Adapter(adapter)),
        Spoken::Unanswered | Spoken::Not => None,
    }
}

/// Every service that files media and is asked over `library.curate`, itself or through
/// the adapter in front of it, but each the operator's choices take out of its form.
pub(crate) fn curators(fillers: &Fillers) -> Vec<Curator<'_>> {
    fillers
        .services()
        .filter(|filler| !filler.media_types.is_empty() && !fillers.passed_over(filler))
        .filter_map(|named| {
            let answering = fillers.fronting(named).unwrap_or(named);
            answering
                .contracted(curate::CAPABILITY, curate::MAJOR)
                .then_some(Curator { named, answering })
        })
        .collect()
}

/// The root folders more than one of `curating` wants, each with the curators wanting it:
/// two curators on one folder would each rewrite the other's files, so such a folder is
/// refused rather than wired.
pub(super) fn contested(curating: &[Curator<'_>]) -> BTreeMap<String, Vec<String>> {
    let claims: Vec<(&str, Vec<RootFolder>)> = curating
        .iter()
        .map(|curator| (curator.name(), wanted_roots(curator.media_types())))
        .collect();
    crate::seed::contested_roots(claims.iter().map(|(name, roots)| (*name, roots.as_slice())))
}

/// The inputs a seed pass reads once and hands to every curator it seeds: the
/// contested-root map across every curator, who fills each ask and the credential each
/// download client answers to, the host data root each root folder is checked against,
/// the loaded baseline to compare with, and whether this is an adopt pass. Grouped so
/// seeding one curator takes the pass and the curator rather than a long list that only
/// `curator` varies across.
pub(super) struct CuratorSeeding<'a> {
    /// Root-folder paths more than one curator wants — refused rather than wired.
    pub(super) contested: &'a BTreeMap<String, Vec<String>>,
    /// Who fills each of the stack's asks, and where each is reached.
    pub(super) fillers: &'a Fillers,
    /// The credential each download client answers to, where it is in hand.
    pub(super) held: &'a Held,
    /// The host directory `/data` resolves to, for the root-folder existence check.
    pub(super) data_root: Option<&'a Path>,
    /// What lemonfiber last recorded — the expected leg of the drift comparison.
    pub(super) expected: &'a crate::baseline::Baseline,
    /// Whether this pass adopts each drifted value as the accepted baseline.
    pub(super) adopt: bool,
}

/// Register a curator's root folders, one per media type, under `/data/media`, and its
/// download clients beside them. Where it cannot be asked yet — it has not finished
/// starting — both are skipped for a re-run rather than failed.
pub(super) async fn seed_curator(
    ctx: &Ctx,
    curator: Curator<'_>,
    seeding: &CuratorSeeding<'_>,
) -> Seeded {
    let wanted = wanted_roots(curator.media_types());
    let clients = wanted_clients(curator, seeding.fillers, seeding.held);
    // What this curator writes is recorded in its own baseline, against the loaded
    // snapshot, so several curators can be seeded at once without sharing one; the
    // caller folds them back into one afterwards.
    let mut records = crate::baseline::Baseline::new();

    // The curator is opened once, for both its root folders and its download clients.
    // One that cannot be asked yet has both skipped for a re-run and nothing recorded.
    let Some(client) = curator.client(ctx).await else {
        return Seeded {
            wirings: not_yet(curator, &wanted, &clients),
            records,
            let_go: Vec::new(),
        };
    };

    // The journal seed records each write into is not persisted: seeding is
    // idempotent, so a partial run is recovered by running it again, not reversed
    // — see the seed module doc.
    let at = ctx.stamp();
    let mut journal = crate::journal::Journal::new();

    // A schema change re-baselines rather than reporting mass drift. The service's own
    // version, read from its status, is compared with the one lemonfiber last recorded:
    // a change, taken with every download client drifted at once, is a service that
    // renamed its fields on upgrade — not the operator hand-editing each — so the
    // current shape is adopted as the new baseline instead of every field reported as
    // drift. A version change alone, with only some fields drifted, is left as the
    // genuine operator edits it is. The live version is recorded either way, so the
    // next run compares against what the service is now on.
    let live_version = client
        .identity()
        .await
        .ok()
        .map(|identity| identity.version);
    let version_changed = match (
        &live_version,
        seeding
            .expected
            .expected(curator.name(), SCHEMA_VERSION_FIELD),
    ) {
        (Some(live), Some(recorded)) => live != recorded,
        _ => false,
    };
    let re_baseline = version_changed
        && !clients.is_empty()
        && client.download_clients().await.is_ok_and(|existing| {
            crate::seed::wholesale_drift(&existing, &clients, seeding.expected, curator.name())
        });
    if let Some(live) = &live_version {
        records.record(curator.name(), SCHEMA_VERSION_FIELD, live, at);
    }

    let mut wirings = crate::seed::wire_root_folders(
        &client,
        curator.name(),
        &wanted,
        crate::seed::Placing {
            contested: seeding.contested,
            root: DATA_ROOT,
            backing: seeding.data_root.map(|data_root| crate::seed::Backing {
                filesystem: ctx.seams.filesystem.as_ref(),
                data_root,
            }),
        },
        &mut journal,
        at,
        ctx.dry_run,
    )
    .await;
    // Before the download clients are appended, `wirings` holds exactly one entry per
    // wanted root folder in order, so each is escalated against the folder it reports
    // on: one the curator files into that resolves to nothing on the host is a root
    // folder pointing where nothing exists — a drift that breaks the stack.
    escalate_broken_roots(
        ctx.seams.filesystem.as_ref(),
        seeding.data_root,
        &wanted,
        &mut wirings,
    )
    .await;
    let taken = crate::seed::take_back_clients(
        &client,
        curator.name(),
        seeding.expected,
        &filled_at(curator, seeding.fillers),
        ctx.dry_run,
    )
    .await;
    wirings.extend(taken.wirings);
    if !clients.is_empty() {
        wirings.extend(
            crate::seed::wire_download_clients(
                &client,
                curator.name(),
                &clients,
                &mut journal,
                &mut crate::seed::Baselines {
                    expected: seeding.expected,
                    records: &mut records,
                    adopt: seeding.adopt || re_baseline,
                    reset: false,
                    rehearsing: ctx.dry_run,
                },
                at,
            )
            .await,
        );
        wirings.extend(untold_folder(curator));
    }
    Seeded {
        wirings,
        records,
        let_go: taken.let_go,
    }
}

/// That `curator` is not told the folder its downloads complete into, where it takes none.
fn untold_folder(curator: Curator<'_>) -> Option<crate::seed::Wiring> {
    if curator.takes_completed() {
        return None;
    }
    let reason = format!(
        "{}, so it is not told the folder its downloads complete into; run {} once its \
         plugin takes one, then run lemonfiber seed",
        COMPLETED.before_said(curator.name()),
        updated(curator.answering)
    );
    Some(crate::seed::Wiring::settled(
        format!("the completed folder into {}", curator.name()),
        crate::seed::State::Unmatched { reason },
    ))
}

/// Each root folder and download client of a curator that cannot be asked yet, skipped
/// for a re-run.
fn not_yet(
    curator: Curator<'_>,
    wanted: &[RootFolder],
    clients: &[DownloadClient],
) -> Vec<crate::seed::Wiring> {
    let mut wirings: Vec<_> = wanted
        .iter()
        .map(|folder| {
            skipped(
                format!("{} root folder in {}", folder.media_type, curator.name()),
                curator.name(),
            )
        })
        .collect();
    wirings.extend(clients.iter().map(|client| {
        skipped(
            format!("{} into {}", client.name, curator.name()),
            curator.name(),
        )
    }));
    wirings
}

/// What seeding one curator came to.
pub(super) struct Seeded {
    /// How each of its connections went.
    pub(super) wirings: Vec<crate::seed::Wiring>,
    /// What it wrote, to fold into the pass's baseline.
    pub(super) records: crate::baseline::Baseline,
    /// The fields of its baseline the pass no longer keeps.
    pub(super) let_go: Vec<String>,
}

/// Where each service filling one of a curator's download asks answers, as it declares,
/// whether or not its credential is in hand, and where each service left to the operator
/// does, so a client of the curator's reaching one is never taken back.
fn filled_at(curator: Curator<'_>, fillers: &Fillers) -> Vec<(String, u16)> {
    pairings(fillers)
        .into_iter()
        .filter(|pairing| pairing.asker == curator.named)
        .filter_map(|pairing| match &pairing.made {
            Ok((Connection::DownloadClient(_), at, _)) => Some(*at),
            _ => None,
        })
        .chain(fillers.unmanaged().filter_map(|one| one.address.as_ref()))
        .map(|at| (at.host.clone(), at.port))
        .collect()
}

/// The download clients a curator is told about: each service filling one of its asks
/// that lemonfiber connects to it as a download client, at the address that service
/// declares, under the category the curator's first media type files as, with the folder
/// that category completes into where the curator takes one.
///
/// None where it manages no category. A filler whose credential is not in hand yet is
/// left out rather than told about with nothing to prove itself with, and a later run
/// that finds the credential tells the curator then.
pub(super) fn wanted_clients(
    curator: Curator<'_>,
    fillers: &Fillers,
    held: &Held,
) -> Vec<DownloadClient> {
    let Some(category) = curator
        .media_types()
        .first()
        .and_then(|media| category_for(media))
    else {
        return Vec::new();
    };
    let completed = curator
        .takes_completed()
        .then(|| super::completed(&category.value));
    let mut wanted = Vec::new();
    for pairing in pairings(fillers) {
        if pairing.asker != curator.named {
            continue;
        }
        let Ok((Connection::DownloadClient(protocol), at, _)) = &pairing.made else {
            continue;
        };
        let Some(credential) = held.of(&super::clients::Holder::of(pairing.filler)) else {
            continue;
        };
        wanted.push(DownloadClient {
            name: pairing.filler.name.clone(),
            host: at.host.clone(),
            port: at.port,
            protocol: protocol.clone(),
            credential: credential.clone(),
            category: category.clone(),
            completed: completed.clone(),
        });
    }
    wanted
}
