//! Which data location a restore leaves the settings naming, and whether it is there.

use std::path::Path;

use serde::Serialize;

use crate::backup::Scope;
use crate::ports::filesystem::Presence;

use super::super::Ctx;
use super::Preview;

/// The data location restored settings name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct DataLocation {
    /// Where it is.
    pub path: String,
    /// Whether it is there on this machine now.
    pub there: bool,
}

/// The location restoring what `would` lists leaves the settings naming: this machine's own
/// where it re-points, and the archive's otherwise. Nothing where the archive holds no
/// settings, or was taken from a machine that named none.
pub(super) async fn located(ctx: &Ctx, would: &Preview) -> Option<DataLocation> {
    let manifest = &would.manifest;
    if !matches!(manifest.scope, Scope::WholeStack) {
        return None;
    }
    let path = would
        .relocation
        .as_ref()
        .map_or(&manifest.data_root, |relocation| &relocation.now);
    if path.is_empty() {
        return None;
    }
    let presence = ctx.seams.volume.presence(Path::new(path)).await;
    Some(DataLocation {
        path: path.clone(),
        there: matches!(presence, Presence::On(_)),
    })
}
