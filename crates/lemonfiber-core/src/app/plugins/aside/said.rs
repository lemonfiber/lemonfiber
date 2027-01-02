//! What the manifests of two versions say of the directories their services mount: whether what
//! is in one goes back with the version, or nobody says whose it is.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::plugin::{Installed, mount_tree};

/// What two versions say of the directories they mount. What either says counts for both, that
/// people put files in one before that it is the service's own.
#[derive(Debug, Default, PartialEq, Eq)]
pub(in crate::app::plugins) struct Said {
    /// Each directory whose files only make sense together with the version, with what they are.
    pub(in crate::app::plugins) state: BTreeMap<PathBuf, String>,
    /// Each directory neither says anything of.
    pub(in crate::app::plugins) unsaid: Vec<PathBuf>,
    /// Each directory left out of a copy since it is put aside whole.
    pub(in crate::app::plugins) apart: Vec<PathBuf>,
}

impl Said {
    /// What `versions` say of the directories they mount beneath `stack`.
    pub(in crate::app::plugins) fn of(versions: [&Installed; 2], stack: &Path) -> Self {
        let mounts: Vec<_> = versions
            .iter()
            .flat_map(|version| &version.services)
            .flat_map(|placed| {
                let own = mount_tree(stack, &placed.service);
                let mounts = placed.fields.mount.iter();
                mounts.map(move |mount| (own.join(&mount.from), mount))
            })
            .collect();
        let is_spared = |at: &PathBuf| mounts.iter().any(|(one, mount)| one == at && mount.spared);
        let state: BTreeMap<PathBuf, String> = mounts
            .iter()
            .filter(|(at, _)| !is_spared(at))
            .filter_map(|(at, mount)| Some((at.clone(), mount.state.clone()?)))
            .collect();
        let mut unsaid: Vec<PathBuf> = mounts
            .iter()
            .map(|(at, _)| at.clone())
            .filter(|at| !state.contains_key(at) && !is_spared(at))
            .collect();
        unsaid.sort();
        unsaid.dedup();
        Self {
            state,
            unsaid,
            apart: Vec::new(),
        }
    }

    /// The same, each directory neither version says anything of left out of a copy.
    pub(in crate::app::plugins) fn without_the_unsaid(mut self) -> Self {
        self.apart.clone_from(&self.unsaid);
        self
    }
}

#[cfg(test)]
mod tests;
