//! The record of what lemonfiber last wrote.
//!
//! Without it a difference is only a difference; with it, an operator's edit can be
//! told from a default that moved. It is the only part of seeding that has to survive
//! between runs.

use std::path::PathBuf;

use super::{Ctx, Path};
use crate::config::store;

/// How the expected-state record read: genuinely absent, read, or there but
/// unreadable.
pub(crate) enum Loaded {
    /// No record was found — a first seed, or none ever formed, or nothing
    /// configured. An empty baseline stands in and drift is assessed against it.
    Fresh,
    /// The record was read.
    Formed(crate::baseline::Baseline),
    /// The record was there but could not be read — its file could not be opened, or
    /// its contents did not parse. Drift cannot be assessed against it.
    Lost,
}

impl Loaded {
    /// The baseline a pass records against, and whether the record it stands in for
    /// was lost: an empty one where nothing was read, so a lost record is never
    /// mistaken for a first seed by the baseline alone.
    pub(crate) fn starting(self) -> (crate::baseline::Baseline, bool) {
        match self {
            Self::Formed(baseline) => (baseline, false),
            Self::Fresh => (crate::baseline::Baseline::new(), false),
            Self::Lost => (crate::baseline::Baseline::new(), true),
        }
    }
}

/// Read the expected-state baseline from where the last run left it, telling a
/// record that is genuinely absent from one that is there but lost.
///
/// It sits beside the environment file in the configuration directory; without that
/// path (nothing configured) there is nowhere to have kept one. A file that is not
/// there is a first seed; one that is there but cannot be opened or does not parse is
/// a loss — distinct, because the first is expected and the second must be reported.
///
/// Only a plain "not found" is read as a first seed. A read that fails any other way
/// — a directory in its place, a permission the run does not hold — is taken as a
/// loss rather than a first seed: the conservative direction, since a record that may
/// be there but unreadable is safer surfaced for the operator to re-baseline than
/// silently treated as one that never existed.
pub(crate) fn load_baseline(ctx: &Ctx) -> Loaded {
    baseline_path(ctx).map_or(Loaded::Fresh, |path| read_at(&path).0)
}

/// The baseline kept at `path`, as [`load_baseline`] reads it, and the text it was read
/// from where it was formed.
pub(super) fn read_at(path: &std::path::Path) -> (Loaded, Option<String>) {
    match std::fs::read_to_string(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (Loaded::Fresh, None),
        Err(_) => (Loaded::Lost, None),
        Ok(text) => match serde_json::from_str(&text) {
            Ok(baseline) => (Loaded::Formed(baseline), Some(text)),
            Err(_) => (Loaded::Lost, None),
        },
    }
}

/// Write the baseline where the next run will read it. Best-effort, like the other
/// records seeding keeps: a run that cannot persist it still wired the stack, and
/// the worst a lost write costs is the next run re-reading current state as the
/// baseline rather than the prior one.
pub(crate) fn save_baseline(ctx: &Ctx, baseline: &crate::baseline::Baseline) {
    let _ = written_baseline(ctx, baseline);
}

/// Write the baseline where the next run will read it, or say why it could not be.
///
/// # Errors
///
/// Returns the store's [`store::Failure`] where the file could not be written.
pub(crate) fn written_baseline(
    ctx: &Ctx,
    baseline: &crate::baseline::Baseline,
) -> Result<(), store::Failure> {
    let Some(path) = baseline_path(ctx) else {
        return Ok(());
    };
    store::write(&path, &serde_json::to_string(baseline).unwrap_or_default())
}

/// Where the baseline is kept: beside the environment file, in the configuration
/// directory, or nowhere when nothing is configured. Derived from the environment
/// file — the one path the context carries — and equal to
/// [`crate::config::paths::Paths::baseline`], which the layout keeps in the same
/// directory; the two must stay in step if that layout ever moves.
pub(super) fn baseline_path(ctx: &Ctx) -> Option<std::path::PathBuf> {
    crate::app::targets::beside_env(ctx, crate::config::paths::BASELINE)
}

/// The baseline field a service's own version is recorded under — a reserved key
/// that cannot collide with a download client's (keyed by endpoint) or any other
/// managed value, so the version rides in the same per-service record without a
/// separate store. Read on a later run to tell a service that upgraded its schema
/// from one still on the version lemonfiber last saw.
pub(super) const SCHEMA_VERSION_FIELD: &str = "schema:version";

/// Raise each wired root folder the host cannot back to a warning.
///
/// A root folder the curator files into must resolve to a directory on the host, where
/// the container's `/data` mount is rooted. One that resolves to nothing — the
/// operator repointed the data root, or the media directory was never created — is a
/// root folder pointing where nothing exists: the curator imports into a void. That
/// breaks the stack, so the folder's wiring is raised from information to a warning
/// naming the missing path and how to fix it.
///
/// Only folders the curator actually holds are checked — the wired and the
/// already-wired. A skipped or refused folder is not one the curator files into, so a
/// missing path there is not yet a break. Nothing is checked where no data root is
/// known, since without it the host path cannot be resolved to confirm or deny.
pub(super) async fn escalate_broken_roots(
    filesystem: &dyn crate::ports::filesystem::FileSystem,
    data_root: Option<&Path>,
    wanted: &[crate::ports::service::RootFolder],
    wirings: &mut [crate::seed::Wiring],
) {
    let Some(data_root) = data_root else {
        return;
    };
    for (folder, wiring) in wanted.iter().zip(wirings.iter_mut()) {
        if !matches!(
            wiring.state,
            crate::seed::State::Wired | crate::seed::State::AlreadyWired
        ) {
            continue;
        }
        let Some(host) = crate::seed::on_host(folder, DATA_ROOT, data_root) else {
            continue;
        };
        if filesystem.canonicalize(&host).await.is_err() {
            wiring.escalate(
                format!(
                    "the root folder points where nothing exists: {}",
                    host.display()
                ),
                "create the directory, or point the folder at a path under the data root"
                    .to_owned(),
            );
        }
    }
}

/// The host data root a pass makes folders beneath and checks them against; or none, and
/// what the report says of it, where it is not there or lost the mount it was on, since a
/// folder made then is made on the disk underneath.
pub(super) async fn rooted(ctx: &Ctx) -> (Option<PathBuf>, Option<crate::seed::Wiring>) {
    match crate::app::engine::grounded::once(ctx).await {
        Ok(()) => (crate::app::targets::data_root(ctx), None),
        Err(refused) => {
            let detail = format!("no folder was made: {}", refused.summary);
            let state = crate::seed::State::Failed { detail };
            let folders = "the media folders beneath the data root".to_owned();
            (None, Some(crate::seed::Wiring::settled(folders, state)))
        }
    }
}

/// Where the operator's data location is mounted inside every service: the tree a
/// root folder must sit within, so the service files where the downloads are
/// hardlinked and the rest of the stack can see them.
///
/// The same mount reconfiguration reasons about when the data location moves, so
/// the two read one constant rather than each holding a path the other could
/// change out from under.
pub(super) use crate::reconfigure::relocating::MOUNT as DATA_ROOT;

/// The root folders a curator wants, one per media type it manages that the stack
/// manifest's vocabulary names, each under the media directory of the mounted data root.
/// Shared by the seed pass and the up-front contested-path check, so both reason about the
/// same set.
pub(super) fn wanted_roots(media_types: &[String]) -> Vec<crate::ports::service::RootFolder> {
    media_types
        .iter()
        .filter_map(|media| {
            media_folder(media).map(|path| crate::ports::service::RootFolder {
                path,
                media_type: media.clone(),
            })
        })
        .collect()
}

/// The folder of the mounted data root the media type `media` is filed in, one folder
/// directly beneath its media directory; none where the stack manifest's vocabulary does
/// not name `media`, so no declaration reaches a folder outside that directory.
pub(super) fn media_folder(media: &str) -> Option<String> {
    let media_root = format!("{DATA_ROOT}/media");
    let folder = format!("{media_root}/{media}");
    let beneath = std::path::Path::new(&folder)
        .strip_prefix(&media_root)
        .ok()
        .map(|rest| rest.components().collect::<Vec<_>>());
    let one_folder = matches!(
        beneath.as_deref(),
        Some([std::path::Component::Normal(name)]) if *name == std::ffi::OsStr::new(media)
    );
    (lemonfiber_manifest::container::MEDIA.contains(&media) && one_folder).then_some(folder)
}
