//! Which installed plugins are first-party: the ones this build embeds from the signed
//! default bundle, by id and the digests of their manifest and their tree, and those an
//! earlier release's bundle pinned that are installed still.
//!
//! Read off the build rather than off the record, so a plugin the build no longer names
//! is third-party at once, however it was installed. What earlier releases pinned says only
//! whose what is installed is: what may be installed is asked of [`EMBEDDED`] alone.

use lemonfiber_bundled::{Earlier, Stage, EARLIER, PINNED};

use super::Installed;

pub use lemonfiber_bundled::FirstParty;

/// Every first-party plugin this build embeds, as the bundle pins them.
pub const EMBEDDED: &[FirstParty] = lemonfiber_bundled::FIRST_PARTY;

/// Every copy an installed plugin is first-party at: each this build embeds, and each an
/// earlier release pinned that was not withdrawn.
pub const TRUSTED: &[FirstParty] = lemonfiber_bundled::TRUSTED;

/// A plugin installed at another copy than the one this build pins for its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Behind {
    /// The newest release whose bundle pinned the copy installed, where one did.
    pub release: Option<&'static str>,
    /// Why that copy is not trusted any more, where it was withdrawn.
    pub withdrawn: Option<&'static str>,
}

/// How `installed` is behind, where this build installs or offers a plugin of its id and
/// what is installed is not the copy it pins.
#[must_use]
pub fn behind(installed: &Installed) -> Option<Behind> {
    let through_the_plugin_path = PINNED.iter().any(|one| {
        one.first_party.plugin == installed.plugin
            && matches!(one.stage, Some(Stage::Installed | Stage::Offered))
    });
    (through_the_plugin_path && !holds(EMBEDDED, installed)).then(|| since(EARLIER, installed))
}

/// What `earlier` says of the copy `installed` is at: nothing where no release pinned it.
fn since(earlier: &[Earlier], installed: &Installed) -> Behind {
    let copy = earlier
        .iter()
        .find(|one| holds(std::slice::from_ref(&one.first_party), installed));
    Behind {
        release: copy.map(|one| one.release),
        withdrawn: copy.and_then(|one| one.withdrawn),
    }
}

/// Whether `installed` is one of `set`, by id, manifest and tree alike.
#[must_use]
pub fn holds(set: &[FirstParty], installed: &Installed) -> bool {
    named(set, &installed.plugin, &installed.manifest, &installed.tree)
}

/// Whether `set` names the plugin `plugin` whose manifest has the digest `manifest` and
/// whose tree has the digest `tree`.
#[must_use]
pub fn named(set: &[FirstParty], plugin: &str, manifest: &str, tree: &str) -> bool {
    set.iter().any(|one| {
        one.plugin == plugin && one.manifest == manifest && !one.tree.is_empty() && one.tree == tree
    })
}

/// Whether `installed` runs in the place of the stack's service `service`: its id is one
/// `set` names, and its record holds a service of that id that `replaces` it.
///
/// An id a build names is installed and updated from the tree that build embeds alone
/// (`ANOTHER_SOURCE`), and a `replaces` from a plugin it does not hold as first-party is
/// refused (`STRANGER_REPLACING`), so nothing installed by hand under such an id gets a
/// record of the two: one that has it was first-party to the build that installed it,
/// whichever copy this build pins. The place is all it says: what is handed a credential
/// is asked of [`holds`].
#[must_use]
pub fn stands_for(set: &[FirstParty], installed: &Installed, service: &str) -> bool {
    set.iter().any(|one| one.plugin == installed.plugin)
        && installed
            .services
            .iter()
            .any(|placed| placed.service == service && placed.replaces.as_deref() == Some(service))
}

#[cfg(test)]
mod tests;
